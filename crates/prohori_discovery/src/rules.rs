//! Declarative, read-only classification of a tool's data directory.

use std::path::{Path, PathBuf};

use prohori_core::{
    Classification, Confidence, EntryKind, Evidence, EvidenceKind, Resource, ResourceCategory,
    RiskLevel,
};
use prohori_filesystem::{EntryMeta, entry_meta};

use crate::{LocationReport, LocationStatus};

#[derive(Clone, Copy, Debug)]
pub enum NameMatch {
    Exact(&'static str),
    /// e.g. `.config.toml` for Codex profile files.
    Suffix(&'static str),
    /// e.g. `AndroidStudio` for versioned directories.
    Prefix(&'static str),
    /// Every child. Only allowed for Protected rules (enforced by a test).
    Any,
}

impl NameMatch {
    fn matches(self, name: &str) -> bool {
        match self {
            NameMatch::Exact(n) => name == n,
            NameMatch::Suffix(s) => name.len() > s.len() && name.ends_with(s),
            NameMatch::Prefix(p) => name.len() > p.len() && name.starts_with(p),
            NameMatch::Any => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    Dir,
    File,
    Any,
}

/// How to classify one documented child of a tool's directory.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub name: NameMatch,
    pub expect: Expect,
    pub category: ResourceCategory,
    pub classification: Classification,
    pub risk: RiskLevel,
    pub confidence: Confidence,
    pub evidence_kind: EvidenceKind,
    pub summary: &'static str,
    pub source: Option<&'static str>,
}

/// A directory to inspect with its rules.
pub struct RootSpec<'a> {
    pub label: &'static str,
    pub path: PathBuf,
    pub rules: &'a [Rule],
    /// Explanation attached to children no rule matches.
    pub unmatched: &'static str,
    /// The user's home folder. A root that is the home folder or contains it is
    /// never classified (an override variable pointing at `$HOME` would otherwise
    /// apply this tool's rules to the user's own folders).
    pub home: Option<&'a Path>,
    /// Whether children no rule matches are reported (as Unknown). `false` for
    /// shared parent folders such as `~/.config/Google`, whose other children
    /// belong to other applications.
    pub report_unmatched: bool,
}

/// Is `root` the home folder, an ancestor of it, or a filesystem root?
pub(crate) fn at_or_above_home(root: &Path, home: Option<&Path>) -> bool {
    if root.parent().is_none() {
        return true;
    }
    let Some(home) = home else { return false };
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let (r, h) = (canon(root), canon(home));
    r == h || h.starts_with(&r) || root == home || home.starts_with(root)
}

fn unknown(path: PathBuf, kind: EntryKind, summary: String) -> Resource {
    Resource {
        path,
        kind,
        category: ResourceCategory::Unrecognized,
        classification: Classification::Unknown,
        risk: RiskLevel::Medium,
        confidence: Confidence::Low,
        evidence: Evidence {
            kind: EvidenceKind::ProhoriPolicy,
            summary,
            source_url: None,
        },
        policy_notes: Vec::new(),
    }
}

fn from_rule(path: PathBuf, kind: EntryKind, rule: &Rule) -> Resource {
    Resource {
        path,
        kind,
        category: rule.category,
        classification: rule.classification,
        risk: rule.risk,
        confidence: rule.confidence,
        evidence: Evidence {
            kind: rule.evidence_kind,
            summary: rule.summary.to_owned(),
            source_url: rule.source.map(str::to_owned),
        },
        policy_notes: Vec::new(),
    }
}

fn kind_ok(expect: Expect, kind: EntryKind) -> bool {
    match expect {
        Expect::Any => true,
        Expect::Dir => kind == EntryKind::Directory,
        Expect::File => kind == EntryKind::File,
    }
}

/// Classify one child entry against the rules.
pub(crate) fn classify_child(
    path: PathBuf,
    meta: &EntryMeta,
    rules: &[Rule],
    unmatched: &str,
) -> Resource {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(rule) = rules.iter().find(|r| r.name.matches(&name)) else {
        return unknown(path, meta.kind, unmatched.to_owned());
    };
    // A catch-all rule may only ever protect.
    if matches!(rule.name, NameMatch::Any) && rule.classification != Classification::Protected {
        debug_assert!(false, "NameMatch::Any used for a non-protected rule");
        return unknown(path, meta.kind, unmatched.to_owned());
    }
    if meta.kind == EntryKind::Symlink || meta.is_reparse_point {
        // Never follow. Keep Protected if documented as such; otherwise unknown.
        if rule.classification == Classification::Protected {
            return from_rule(path, meta.kind, rule);
        }
        return unknown(
            path,
            meta.kind,
            format!("Link or reparse point where \"{name}\" was expected; target not inspected."),
        );
    }
    if !kind_ok(rule.expect, meta.kind) {
        if rule.classification == Classification::Protected {
            return from_rule(path, meta.kind, rule);
        }
        return unknown(
            path,
            meta.kind,
            format!(
                "\"{name}\" has an unexpected type ({}); not classified.",
                meta.kind.as_str()
            ),
        );
    }
    from_rule(path, meta.kind, rule)
}

/// Inspect a root directory: one resource per direct child.
pub(crate) fn inspect_root(spec: &RootSpec<'_>) -> (LocationReport, Vec<Resource>) {
    let report = |status| LocationReport {
        label: spec.label.to_owned(),
        path: spec.path.clone(),
        status,
    };
    if at_or_above_home(&spec.path, spec.home) {
        return (
            report(LocationStatus::NotInspected(
                "this location is your home folder or contains it; Prohori will not apply a tool's rules to it"
                    .into(),
            )),
            Vec::new(),
        );
    }
    let meta = match entry_meta(&spec.path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (report(LocationStatus::Missing), Vec::new());
        }
        Err(e) => {
            return (
                report(LocationStatus::Inaccessible(e.to_string())),
                Vec::new(),
            );
        }
    };
    if meta.kind == EntryKind::Symlink || meta.is_reparse_point {
        let r = unknown(
            spec.path.clone(),
            meta.kind,
            "This location is a link; Prohori does not follow links, so its contents were not inspected."
                .to_owned(),
        );
        return (
            report(LocationStatus::NotInspected(
                "symbolic link or reparse point".into(),
            )),
            vec![r],
        );
    }
    if meta.kind != EntryKind::Directory {
        let r = unknown(
            spec.path.clone(),
            meta.kind,
            "Expected a directory here.".to_owned(),
        );
        return (
            report(LocationStatus::NotInspected("not a directory".into())),
            vec![r],
        );
    }
    let rd = match std::fs::read_dir(&spec.path) {
        Ok(rd) => rd,
        Err(e) => {
            return (
                report(LocationStatus::Inaccessible(e.to_string())),
                Vec::new(),
            );
        }
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        let Ok(md) = entry.metadata() else { continue };
        let meta = EntryMeta::from_metadata(&md);
        if !spec.report_unmatched {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !spec.rules.iter().any(|r| r.name.matches(&name)) {
                continue;
            }
        }
        out.push(classify_child(
            entry.path(),
            &meta,
            spec.rules,
            spec.unmatched,
        ));
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    (report(LocationStatus::Present), out)
}

/// Inspect a single documented file outside any root (e.g. `~/.claude.json`).
pub(crate) fn inspect_file(
    label: &'static str,
    path: &Path,
    rule: &Rule,
) -> (LocationReport, Option<Resource>) {
    let report = |status| LocationReport {
        label: label.to_owned(),
        path: path.to_path_buf(),
        status,
    };
    match entry_meta(path) {
        Ok(meta) => (
            report(LocationStatus::Present),
            Some(classify_child(
                path.to_path_buf(),
                &meta,
                std::slice::from_ref(rule),
                "",
            )),
        ),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            (report(LocationStatus::Missing), None)
        }
        Err(e) => (report(LocationStatus::Inaccessible(e.to_string())), None),
    }
}

/// Names of entries in a directory (no metadata, no contents). Empty if unreadable.
pub(crate) fn child_names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Compact rule constructor used by detector tables.
#[allow(clippy::too_many_arguments)]
pub(crate) const fn rule(
    name: NameMatch,
    expect: Expect,
    category: ResourceCategory,
    classification: Classification,
    risk: RiskLevel,
    confidence: Confidence,
    evidence_kind: EvidenceKind,
    summary: &'static str,
    source: Option<&'static str>,
) -> Rule {
    Rule {
        name,
        expect,
        category,
        classification,
        risk,
        confidence,
        evidence_kind,
        summary,
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_at_or_above_home_are_refused_and_report_why() {
        let t = tempfile::tempdir().expect("tempdir");
        let home = std::fs::canonicalize(t.path()).expect("canon").join("u");
        std::fs::create_dir_all(home.join("git/project")).expect("mkdir");
        let rules = [rule(
            NameMatch::Exact("git"),
            Expect::Dir,
            ResourceCategory::Cache,
            Classification::ReviewRequired,
            RiskLevel::Low,
            Confidence::High,
            EvidenceKind::OfficialDocumentation,
            "s",
            Some("https://example.invalid"),
        )];
        for root in [
            home.clone(),
            home.join("."),
            t.path().to_path_buf(),
            PathBuf::from("/"),
        ] {
            let (loc, res) = inspect_root(&RootSpec {
                label: "x",
                path: root.clone(),
                rules: &rules,
                unmatched: "",
                home: Some(&home),
                report_unmatched: true,
            });
            assert!(res.is_empty(), "{} classified children", root.display());
            assert!(
                matches!(loc.status, LocationStatus::NotInspected(ref why) if why.contains("home folder"))
            );
        }
        // A real subfolder of home is fine.
        let (loc, _) = inspect_root(&RootSpec {
            label: "x",
            path: home.join("git"),
            rules: &rules,
            unmatched: "",
            home: Some(&home),
            report_unmatched: true,
        });
        assert_eq!(loc.status, LocationStatus::Present);
    }

    #[test]
    fn catch_all_rules_can_only_protect() {
        let t = tempfile::tempdir().expect("tempdir");
        let dir = t.path().join("d");
        std::fs::create_dir_all(dir.join("child")).expect("mkdir");
        let bad = [rule(
            NameMatch::Any,
            Expect::Any,
            ResourceCategory::Cache,
            Classification::VerifiedDisposable,
            RiskLevel::Low,
            Confidence::High,
            EvidenceKind::OfficialDocumentation,
            "s",
            Some("https://example.invalid"),
        )];
        let meta = entry_meta(&dir.join("child")).expect("meta");
        let r = std::panic::catch_unwind(|| classify_child(dir.join("child"), &meta, &bad, "u"));
        // Debug builds assert; release builds fall back to Unknown. Either way: never disposable.
        if let Ok(r) = r {
            assert_eq!(r.classification, Classification::Unknown);
        }
    }
}
