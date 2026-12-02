//! Safety policy applied after detectors.
//!
//! Detectors may misidentify data. This crate is the last word on
//! classification, and it only ever moves a resource *towards* safety:
//!
//! `VerifiedDisposable` → `ReviewRequired` → `Unknown` → `Protected`
//!
//! Guards, in order:
//! 1. **Protected names**: credential, key, VCS and database names are Protected,
//!    whatever the detector said.
//! 2. **Evidence bar**: `VerifiedDisposable` needs official documentation, a cited
//!    source and high confidence; otherwise `ReviewRequired`.
//! 3. **Type**: only real files and directories can be disposable; links are `Unknown`.
//! 4. **Contents**: a disposable directory is walked (bounded, no links followed).
//!    Any protected name, link, unreadable entry or an oversized tree downgrades it
//!    to `ReviewRequired`; a protected name also raises its risk to at least medium.
//! 5. **Review contents**: a low-risk `ReviewRequired` directory (the only kind of
//!    review item that can be offered for cleanup) gets the same walk; a protected
//!    name inside raises its risk to medium, so it is no longer offered.
//!
//! Only directory listings and `lstat` metadata are used; nothing is read or changed.

use std::path::Path;

use prohori_core::{
    Classification, Confidence, EntryKind, EvidenceKind, Resource, ResourceCategory, RiskLevel,
};
use prohori_filesystem::{EntryMeta, entry_meta};

/// Limits for the content check.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub max_entries: usize,
    pub max_depth: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            max_entries: 1_000_000,
            max_depth: 32,
        }
    }
}

/// Safety rank: higher is more protective. Guards never lower it.
pub fn safety_rank(c: Classification) -> u8 {
    match c {
        Classification::VerifiedDisposable => 0,
        Classification::ReviewRequired => 1,
        Classification::Unknown => 2,
        Classification::Protected => 3,
    }
}

const PROTECTED_EXACT: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    ".netrc",
    ".npmrc",
    ".pypirc",
    ".git-credentials",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
    "adbkey",
    "adbkey.pub",
    "credentials",
    "credentials.json",
    ".credentials.json",
    "auth.json",
    "token",
    "tokens.json",
    "secrets",
    "secrets.json",
    "keychain",
    "known_hosts",
    "authorized_keys",
];
const PROTECTED_PREFIX: &[&str] = &[".env", "id_rsa", "id_ed25519", "id_ecdsa"];
const PROTECTED_SUFFIX: &[&str] = &[
    ".pem",
    ".key",
    ".p12",
    ".pfx",
    ".kdbx",
    ".keychain",
    ".keychain-db",
    ".sqlite",
    ".sqlite3",
    ".db",
    ".vscdb",
    ".gpg",
    ".asc",
    ".jks",
    ".keystore",
];

/// Why a name is protected, if it is.
pub fn protected_name_reason(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    let lower = lower.as_str();
    if PROTECTED_EXACT.contains(&lower) || PROTECTED_PREFIX.iter().any(|p| lower.starts_with(p)) {
        return Some("credential, key or version-control name");
    }
    if PROTECTED_SUFFIX.iter().any(|s| lower.ends_with(s)) {
        return Some("credential, key or database file type");
    }
    None
}

/// Apply all guards to one resource.
pub fn enforce(mut r: Resource, policy: &Policy) -> Resource {
    let before = r.classification;

    // 1. Protected names.
    if let Some(name) = r.path.file_name().map(|n| n.to_string_lossy().into_owned())
        && let Some(reason) = protected_name_reason(&name)
        && r.classification != Classification::Protected
    {
        r.classification = Classification::Protected;
        if r.category == ResourceCategory::Unrecognized {
            r.category = ResourceCategory::Credentials;
        }
        r.policy_notes.push(format!(
            "Protected by Prohori policy: \"{name}\" is a {reason}."
        ));
        return finish(r, before);
    }

    if r.classification == Classification::ReviewRequired
        && r.risk == RiskLevel::Low
        && r.kind == EntryKind::Directory
        && let Err(ContentIssue::ProtectedName(why)) = check_contents(&r.path, policy)
    {
        r.risk = RiskLevel::Medium;
        r.policy_notes.push(format!(
            "Higher risk, not offered for cleanup: {why} Use the tool's own cleanup command instead."
        ));
        return finish(r, before);
    }

    if r.classification != Classification::VerifiedDisposable {
        return finish(r, before);
    }

    // 2. Evidence bar.
    if r.evidence.kind != EvidenceKind::OfficialDocumentation
        || r.evidence.source_url.is_none()
        || r.confidence != Confidence::High
    {
        r.classification = Classification::ReviewRequired;
        r.policy_notes.push(
            "Needs review: disposability is not backed by high-confidence official documentation."
                .into(),
        );
        return finish(r, before);
    }

    // 3. Type.
    match r.kind {
        EntryKind::File => {}
        EntryKind::Directory => {
            // 4. Contents.
            match check_contents(&r.path, policy) {
                Ok(()) => {}
                Err(ContentIssue::ProtectedName(why)) => {
                    r.classification = Classification::ReviewRequired;
                    r.risk = r.risk.max(RiskLevel::Medium);
                    r.policy_notes.push(format!("Needs review: {why}"));
                }
                Err(ContentIssue::Other(why)) => {
                    r.classification = Classification::ReviewRequired;
                    r.policy_notes.push(format!("Needs review: {why}"));
                }
            }
        }
        EntryKind::Symlink | EntryKind::Other => {
            r.classification = Classification::Unknown;
            r.policy_notes
                .push("Unknown: links and special files are never disposable.".into());
        }
    }
    finish(r, before)
}

fn finish(r: Resource, before: Classification) -> Resource {
    debug_assert!(safety_rank(r.classification) >= safety_rank(before));
    r
}

/// Could cleanup offer this resource? Mirrors `prohori_cleanup::offerable`.
pub fn offerable(r: &Resource) -> bool {
    match r.classification {
        Classification::VerifiedDisposable => true,
        Classification::ReviewRequired => r.risk == RiskLevel::Low,
        Classification::Protected | Classification::Unknown => false,
    }
}

/// Does any component of `path` look like a credential, key, VCS or database name?
pub fn path_has_protected_component(path: &Path) -> Option<String> {
    path.components().find_map(|c| {
        let name = c.as_os_str().to_string_lossy();
        protected_name_reason(&name).map(|why| format!("\"{name}\" is a {why}"))
    })
}

fn overlaps(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// Apply the user's rules across *all* resources of one detection (after
/// [`enforce`]). Monotonic: it only ever makes resources Protected.
///
/// - A protect rule protects every resource it overlaps: at or under the rule's
///   path, and also any resource that *contains* it (moving that resource would
///   move the protected folder).
/// - A resource from a review rule is protected if it overlaps any other
///   detected resource (another tool's data, or another rule), or if its path
///   passes through a credential-like name.
pub fn apply_user_rules<'a>(
    resources: impl IntoIterator<Item = &'a mut Resource>,
    rules: &[prohori_core::UserRule],
) {
    let mut all: Vec<&mut Resource> = resources.into_iter().collect();
    let snapshot: Vec<(std::path::PathBuf, bool)> = all
        .iter()
        .map(|r| (r.path.clone(), r.evidence.kind == EvidenceKind::UserRule))
        .collect();
    for (i, r) in all.iter_mut().enumerate() {
        let before = r.classification;
        let protect = |r: &mut Resource, note: String| {
            if r.classification != Classification::Protected {
                r.classification = Classification::Protected;
            }
            r.policy_notes.push(note);
        };
        for rule in rules
            .iter()
            .filter(|x| x.kind == prohori_core::UserRuleKind::Protect)
        {
            if overlaps(&r.path, &rule.path) {
                protect(
                    r,
                    format!("Protected by your rule for {}.", rule.path.display()),
                );
                break;
            }
        }
        if snapshot[i].1 && r.classification != Classification::Protected {
            if let Some(why) = path_has_protected_component(&r.path) {
                protect(r, format!("Your review rule cannot be used here: {why}."));
            } else if let Some((other, _)) = snapshot
                .iter()
                .enumerate()
                .find(|(j, (p, _))| *j != i && overlaps(&r.path, p))
                .map(|(_, x)| x)
            {
                protect(
                    r,
                    format!(
                        "Your review rule overlaps {}, which is classified separately; it is not offered.",
                        other.display()
                    ),
                );
            }
        }
        debug_assert!(safety_rank(r.classification) >= safety_rank(before));
    }
}

enum ContentIssue {
    ProtectedName(String),
    Other(String),
}

pub fn enforce_all(resources: Vec<Resource>, policy: &Policy) -> Vec<Resource> {
    resources.into_iter().map(|r| enforce(r, policy)).collect()
}

/// Bounded, link-free walk proving a directory holds no protected-looking data.
fn check_contents(root: &Path, policy: &Policy) -> Result<(), ContentIssue> {
    use ContentIssue::Other;
    let meta = entry_meta(root).map_err(|e| Other(format!("could not inspect it ({e}).")))?;
    if !meta.is_traversable_dir() {
        return Err(Other("it is no longer a plain directory.".into()));
    }
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut seen = 0usize;
    let read_err = |e: std::io::Error| Other(format!("part of it could not be read ({e})."));
    while let Some((dir, depth)) = stack.pop() {
        let rd = std::fs::read_dir(&dir).map_err(read_err)?;
        for entry in rd {
            let entry = entry.map_err(read_err)?;
            seen += 1;
            if seen > policy.max_entries {
                return Err(Other(format!(
                    "it has more than {} entries to verify.",
                    policy.max_entries
                )));
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(reason) = protected_name_reason(&name) {
                return Err(ContentIssue::ProtectedName(format!(
                    "it contains \"{name}\", a {reason}."
                )));
            }
            let md = entry.metadata().map_err(read_err)?;
            let m = EntryMeta::from_metadata(&md);
            match m.kind {
                EntryKind::Symlink => return Err(Other("it contains links.".into())),
                EntryKind::Other => return Err(Other("it contains special files.".into())),
                EntryKind::Directory if m.is_reparse_point => {
                    return Err(Other("it contains junctions or reparse points.".into()));
                }
                EntryKind::Directory => {
                    if depth + 1 > policy.max_depth {
                        return Err(Other("it is nested too deeply to verify.".into()));
                    }
                    stack.push((entry.path(), depth + 1));
                }
                EntryKind::File => {}
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use prohori_core::{Evidence, RiskLevel};
    use std::fs;

    fn res(
        path: &Path,
        kind: EntryKind,
        class: Classification,
        ev: EvidenceKind,
        conf: Confidence,
    ) -> Resource {
        Resource {
            path: path.to_path_buf(),
            kind,
            category: ResourceCategory::Cache,
            classification: class,
            risk: RiskLevel::Low,
            confidence: conf,
            evidence: Evidence {
                kind: ev,
                summary: "s".into(),
                source_url: Some("https://example.invalid/doc".into()),
            },
            policy_notes: vec![],
        }
    }

    fn disposable(path: &Path, kind: EntryKind) -> Resource {
        res(
            path,
            kind,
            Classification::VerifiedDisposable,
            EvidenceKind::OfficialDocumentation,
            Confidence::High,
        )
    }

    #[test]
    fn clean_documented_cache_stays_disposable() {
        let t = tempfile::tempdir().expect("tempdir");
        let c = t.path().join("cache");
        fs::create_dir_all(c.join("sub")).expect("mkdir");
        fs::write(c.join("changelog.md"), b"x").expect("write");
        fs::write(c.join("sub/blob.bin"), b"x").expect("write");
        let r = enforce(disposable(&c, EntryKind::Directory), &Policy::default());
        assert_eq!(
            r.classification,
            Classification::VerifiedDisposable,
            "{:?}",
            r.policy_notes
        );
        assert!(r.cleanup_eligible());
    }

    #[test]
    fn protected_names_override_any_detector() {
        let t = tempfile::tempdir().expect("tempdir");
        for name in [
            ".env.local",
            "id_ed25519",
            "auth.json",
            "state.vscdb",
            "db.sqlite3",
            ".git",
            "server.PEM",
        ] {
            for class in Classification::ALL {
                let r = enforce(
                    res(
                        &t.path().join(name),
                        EntryKind::File,
                        *class,
                        EvidenceKind::OfficialDocumentation,
                        Confidence::High,
                    ),
                    &Policy::default(),
                );
                assert_eq!(
                    r.classification,
                    Classification::Protected,
                    "{name} from {class:?}"
                );
                assert!(!r.cleanup_eligible());
            }
        }
    }

    #[test]
    fn weak_evidence_cannot_be_disposable() {
        let t = tempfile::tempdir().expect("tempdir");
        let c = t.path().join("cache");
        fs::create_dir(&c).expect("mkdir");
        for (ev, conf) in [
            (EvidenceKind::CommunityReport, Confidence::High),
            (EvidenceKind::ProhoriPolicy, Confidence::High),
            (EvidenceKind::OfficialDocumentation, Confidence::Medium),
        ] {
            let r = enforce(
                res(
                    &c,
                    EntryKind::Directory,
                    Classification::VerifiedDisposable,
                    ev,
                    conf,
                ),
                &Policy::default(),
            );
            assert_eq!(r.classification, Classification::ReviewRequired);
        }
        let mut no_source = disposable(&c, EntryKind::Directory);
        no_source.evidence.source_url = None;
        assert_eq!(
            enforce(no_source, &Policy::default()).classification,
            Classification::ReviewRequired
        );
    }

    #[test]
    fn disposable_dir_with_secret_inside_is_downgraded() {
        let t = tempfile::tempdir().expect("tempdir");
        let c = t.path().join("cache");
        fs::create_dir_all(c.join("deep/er")).expect("mkdir");
        fs::write(c.join("deep/er/.env"), b"SECRET=1").expect("write");
        let r = enforce(disposable(&c, EntryKind::Directory), &Policy::default());
        assert_eq!(r.classification, Classification::ReviewRequired);
        assert!(r.policy_notes[0].contains(".env"));
    }

    #[cfg(unix)]
    #[test]
    fn disposable_dir_with_link_is_downgraded_and_links_are_never_disposable() {
        let t = tempfile::tempdir().expect("tempdir");
        let c = t.path().join("cache");
        fs::create_dir(&c).expect("mkdir");
        std::os::unix::fs::symlink(t.path(), c.join("escape")).expect("symlink");
        let r = enforce(disposable(&c, EntryKind::Directory), &Policy::default());
        assert_eq!(r.classification, Classification::ReviewRequired);

        let link = t.path().join("cache_link");
        std::os::unix::fs::symlink(&c, &link).expect("symlink");
        let r = enforce(disposable(&link, EntryKind::Symlink), &Policy::default());
        assert_eq!(r.classification, Classification::Unknown);
    }

    #[test]
    fn oversized_or_deep_trees_are_not_verified() {
        let t = tempfile::tempdir().expect("tempdir");
        let c = t.path().join("cache");
        fs::create_dir(&c).expect("mkdir");
        for i in 0..20 {
            fs::write(c.join(format!("f{i}")), b"").expect("write");
        }
        let small = Policy {
            max_entries: 10,
            max_depth: 32,
        };
        assert_eq!(
            enforce(disposable(&c, EntryKind::Directory), &small).classification,
            Classification::ReviewRequired
        );

        let mut d = c.join("a");
        for _ in 0..5 {
            fs::create_dir_all(&d).expect("mkdir");
            d = d.join("a");
        }
        let shallow = Policy {
            max_entries: 1000,
            max_depth: 2,
        };
        assert_eq!(
            enforce(disposable(&c, EntryKind::Directory), &shallow).classification,
            Classification::ReviewRequired
        );
    }

    #[test]
    fn low_risk_review_dir_with_secret_becomes_medium_risk() {
        let t = tempfile::tempdir().expect("tempdir");
        let c = t.path().join("hosted");
        fs::create_dir_all(c.join("pkg/test")).expect("mkdir");
        fs::write(c.join("pkg/test/server.pem"), b"x").expect("write");
        let mut r = res(
            &c,
            EntryKind::Directory,
            Classification::ReviewRequired,
            EvidenceKind::OfficialDocumentation,
            Confidence::High,
        );
        r.risk = RiskLevel::Low;
        assert!(offerable(&r));
        let out = enforce(r, &Policy::default());
        assert_eq!(out.classification, Classification::ReviewRequired);
        assert_eq!(out.risk, RiskLevel::Medium);
        assert!(!offerable(&out));
        assert!(out.policy_notes[0].contains("server.pem"));

        // Clean low-risk review dirs stay offerable.
        let clean = t.path().join("clean");
        fs::create_dir(&clean).expect("mkdir");
        fs::write(clean.join("a.jar"), b"x").expect("write");
        let mut r = res(
            &clean,
            EntryKind::Directory,
            Classification::ReviewRequired,
            EvidenceKind::OfficialDocumentation,
            Confidence::High,
        );
        r.risk = RiskLevel::Low;
        assert!(offerable(&enforce(r, &Policy::default())));
    }

    #[test]
    fn disposable_dir_with_secret_is_raised_to_medium_risk() {
        let t = tempfile::tempdir().expect("tempdir");
        let c = t.path().join("cache");
        fs::create_dir(&c).expect("mkdir");
        fs::write(c.join("adbkey"), b"k").expect("write");
        let out = enforce(disposable(&c, EntryKind::Directory), &Policy::default());
        assert_eq!(
            (out.classification, out.risk),
            (Classification::ReviewRequired, RiskLevel::Medium)
        );
        assert!(!offerable(&out));
    }

    #[test]
    fn missing_disposable_dir_is_downgraded() {
        let t = tempfile::tempdir().expect("tempdir");
        let r = enforce(
            disposable(&t.path().join("gone"), EntryKind::Directory),
            &Policy::default(),
        );
        assert_eq!(r.classification, Classification::ReviewRequired);
    }

    /// Exhaustive: no guard ever makes anything less safe, and unknown or
    /// protected input never becomes eligible.
    #[test]
    fn guards_are_monotonic_and_never_promote() {
        let t = tempfile::tempdir().expect("tempdir");
        let dir = t.path().join("cache");
        fs::create_dir(&dir).expect("mkdir");
        let file = t.path().join("notes.txt");
        fs::write(&file, b"x").expect("write");
        let kinds = [
            EntryKind::File,
            EntryKind::Directory,
            EntryKind::Symlink,
            EntryKind::Other,
        ];
        let evs = [
            EvidenceKind::OfficialDocumentation,
            EvidenceKind::CommunityReport,
            EvidenceKind::ProhoriPolicy,
        ];
        let confs = [Confidence::Low, Confidence::Medium, Confidence::High];
        for path in [&dir, &file] {
            for kind in kinds {
                for class in Classification::ALL {
                    for ev in evs {
                        for conf in confs {
                            let out =
                                enforce(res(path, kind, *class, ev, conf), &Policy::default());
                            assert!(safety_rank(out.classification) >= safety_rank(*class));
                            if matches!(
                                class,
                                Classification::Protected
                                    | Classification::Unknown
                                    | Classification::ReviewRequired
                            ) {
                                assert!(!out.cleanup_eligible());
                            }
                        }
                    }
                }
            }
        }
    }

    fn user_res(path: &Path) -> Resource {
        let mut r = res(
            path,
            EntryKind::Directory,
            Classification::ReviewRequired,
            EvidenceKind::UserRule,
            Confidence::High,
        );
        r.risk = RiskLevel::Low;
        r.category = ResourceCategory::UserSelected;
        r
    }

    fn rule(path: &Path, kind: prohori_core::UserRuleKind) -> prohori_core::UserRule {
        prohori_core::UserRule {
            id: 1,
            path: path.to_path_buf(),
            kind,
            note: String::new(),
            created_at_ms: 0,
        }
    }

    #[test]
    fn protect_rules_cover_descendants_and_containers() {
        let base = Path::new("/h/.gradle");
        let mut caches = res(
            &base.join("caches"),
            EntryKind::Directory,
            Classification::ReviewRequired,
            EvidenceKind::OfficialDocumentation,
            Confidence::High,
        );
        caches.risk = RiskLevel::Low;
        let mut cache = disposable(Path::new("/h/.npm/_cacache"), EntryKind::Directory);
        let mut other = disposable(Path::new("/h/.claude/cache"), EntryKind::Directory);
        let rules = [
            rule(
                &base.join("caches/keep-me"),
                prohori_core::UserRuleKind::Protect,
            ), // inside caches
            rule(Path::new("/h/.npm"), prohori_core::UserRuleKind::Protect), // contains _cacache
        ];
        apply_user_rules([&mut caches, &mut cache, &mut other], &rules);
        assert_eq!(
            caches.classification,
            Classification::Protected,
            "contains a protected folder"
        );
        assert_eq!(
            cache.classification,
            Classification::Protected,
            "under a protected folder"
        );
        assert_eq!(
            other.classification,
            Classification::VerifiedDisposable,
            "unrelated item untouched"
        );
        assert!(!offerable(&caches) && !offerable(&cache));
    }

    #[test]
    fn review_rules_never_overlap_other_data_or_credentials() {
        let mut projects = res(
            Path::new("/h/.claude/projects"),
            EntryKind::Directory,
            Classification::Protected,
            EvidenceKind::OfficialDocumentation,
            Confidence::High,
        );
        let mut whole_claude = user_res(Path::new("/h/.claude"));
        let mut inside = user_res(Path::new("/h/.claude/projects/p"));
        let mut ssh = user_res(Path::new("/h/.ssh/old"));
        let mut fine = user_res(Path::new("/h/old-builds"));
        apply_user_rules(
            [
                &mut projects,
                &mut whole_claude,
                &mut inside,
                &mut ssh,
                &mut fine,
            ],
            &[],
        );
        assert_eq!(whole_claude.classification, Classification::Protected);
        assert_eq!(inside.classification, Classification::Protected);
        assert_eq!(ssh.classification, Classification::Protected);
        assert_eq!(fine.classification, Classification::ReviewRequired);
        assert!(offerable(&fine));
        assert_eq!(projects.classification, Classification::Protected);
    }

    #[test]
    fn user_rule_overlay_is_monotonic() {
        for class in Classification::ALL {
            let mut r = res(
                Path::new("/h/x"),
                EntryKind::Directory,
                *class,
                EvidenceKind::UserRule,
                Confidence::High,
            );
            let was = offerable(&r);
            apply_user_rules(
                [&mut r],
                &[rule(Path::new("/h"), prohori_core::UserRuleKind::Review)],
            );
            assert!(safety_rank(r.classification) >= safety_rank(*class));
            assert!(was || !offerable(&r));
        }
    }

    #[test]
    fn classifier_source_has_no_mutating_calls() {
        let src = include_str!("lib.rs");
        let code = src.split("#[cfg(test)]").next().unwrap_or(src);
        for f in [
            "remove_file",
            "remove_dir",
            "fs::rename",
            "fs::write",
            "File::open",
            "OpenOptions",
            "create_dir",
        ] {
            assert!(!code.contains(f), "classifier contains `{f}`");
        }
    }
}
