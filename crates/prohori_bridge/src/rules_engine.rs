//! Validation and storage of user rules.

use std::path::{Component, Path, PathBuf};

use anyhow::{anyhow, bail};
use prohori_classifier::{path_has_protected_component, Policy};
use prohori_core::{EvidenceKind, UserRule, UserRuleKind};
use prohori_discovery::{discover_classified, DetectContext};

use crate::api::rules::{UserRuleDto, UserRuleKindDto};
use crate::engine::Engine;

pub const MAX_NOTE_CHARS: usize = 200;

fn dto(r: &UserRule) -> UserRuleDto {
    UserRuleDto {
        id: r.id,
        path: r.path.to_string_lossy().into_owned(),
        kind: match r.kind {
            UserRuleKind::Protect => UserRuleKindDto::Protect,
            UserRuleKind::Review => UserRuleKindDto::Review,
        },
        note: r.note.clone(),
        created_at_ms: r.created_at_ms,
    }
}

fn overlaps(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

impl Engine {
    pub fn list_user_rules(&self) -> anyhow::Result<Vec<UserRuleDto>> {
        Ok(self.db()?.list_user_rules()?.iter().map(dto).collect())
    }

    pub fn delete_user_rule(&self, id: i64) -> anyhow::Result<()> {
        Ok(self.db()?.delete_user_rule(id)?)
    }

    pub fn add_user_rule(
        &self,
        path: &str,
        kind: UserRuleKindDto,
        note: &str,
        ctx: Option<DetectContext>,
    ) -> anyhow::Result<UserRuleDto> {
        let note: String = note.trim().chars().take(MAX_NOTE_CHARS).collect();
        let p = PathBuf::from(path.trim());
        if p.as_os_str().is_empty() || !p.is_absolute() {
            bail!("the path must be absolute");
        }
        if p.components().any(|c| matches!(c, Component::ParentDir)) {
            bail!("the path must not contain '..'");
        }
        let kind = match kind {
            UserRuleKindDto::Protect => UserRuleKind::Protect,
            UserRuleKindDto::Review => {
                self.validate_review_path(&p, ctx)?;
                UserRuleKind::Review
            }
        };
        let id = self
            .db()?
            .add_user_rule(&p.to_string_lossy(), kind, &note)?;
        let rule = self
            .db()?
            .list_user_rules()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| anyhow!("rule vanished"))?;
        Ok(dto(&rule))
    }

    fn validate_review_path(&self, p: &Path, ctx: Option<DetectContext>) -> anyhow::Result<()> {
        let ctx = self.detect_context(ctx)?;
        let home = ctx
            .dirs
            .home
            .clone()
            .ok_or_else(|| anyhow!("your home folder could not be determined"))?;
        if !p.starts_with(&home) || p == home {
            bail!("review rules must point to a folder inside your home folder (not the home folder itself)");
        }
        let md = std::fs::symlink_metadata(p).map_err(|e| anyhow!("cannot use this path: {e}"))?;
        if md.file_type().is_symlink() || !(md.is_dir() || md.is_file()) {
            bail!("only plain files and folders can be reviewed (not links)");
        }
        if let Some(why) = path_has_protected_component(p) {
            bail!("refused: {why}");
        }
        for r in ctx.user_rules.iter() {
            if r.kind == UserRuleKind::Review && overlaps(p, &r.path) {
                bail!(
                    "it overlaps your existing review rule for {}",
                    r.path.display()
                );
            }
            if r.kind == UserRuleKind::Protect && overlaps(p, &r.path) {
                bail!("it overlaps your protect rule for {}", r.path.display());
            }
        }
        for app in discover_classified(&ctx, &Policy::default()) {
            for res in app
                .resources
                .iter()
                .filter(|r| r.evidence.kind != EvidenceKind::UserRule)
            {
                if overlaps(p, &res.path) {
                    bail!(
                        "it overlaps {} ({}), which Prohori already classifies; it cannot also be a review rule",
                        res.path.display(),
                        app.display_name
                    );
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use prohori_platform::process::{FixedProcessProbe, ProcessCheck};

    use super::*;
    // Used by the quarantine tests, which run where the store exists (Unix).
    #[cfg(unix)]
    use crate::api::cleanup::CleanupApprovalDto;
    #[cfg(unix)]
    use crate::api::discovery::ClassificationDto;

    struct Fx {
        _t: tempfile::TempDir,
        home: PathBuf,
        engine: Engine,
    }

    fn fx() -> Fx {
        let t = tempfile::tempdir().expect("tempdir");
        let base = fs::canonicalize(t.path()).expect("canon");
        let home = base.join("home");
        for (rel, n) in [
            (".claude/cache/changelog.md", 300usize),
            (".claude/projects/p/s.jsonl", 5000),
            ("old-builds/app/out.bin", 4000),
            ("Documents/thesis.docx", 10),
        ] {
            let p = home.join(rel);
            fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
            fs::write(&p, vec![1u8; n]).expect("write");
        }
        let (engine, _) = Engine::open_with(
            &base.join("data"),
            Arc::new(FixedProcessProbe(ProcessCheck::NotRunning)),
        )
        .expect("open");
        Fx {
            _t: t,
            home,
            engine,
        }
    }

    impl Fx {
        fn ctx(&self) -> DetectContext {
            crate::test_support::host_ctx(&self.home)
        }
        /// `rel` starting with `/` is absolute from the filesystem root (`/` on
        /// Unix, the home folder's drive on Windows); otherwise home-relative.
        fn abs(&self, rel: &str) -> PathBuf {
            match rel.strip_prefix('/') {
                Some(r) => self.home.ancestors().last().expect("root").join(r),
                None => self.home.join(rel),
            }
        }
        fn add(&self, rel: &str, kind: UserRuleKindDto) -> anyhow::Result<UserRuleDto> {
            let p = self.abs(rel);
            self.engine
                .add_user_rule(&p.to_string_lossy(), kind, "test", Some(self.ctx()))
        }
    }

    #[test]
    fn unsafe_review_rules_are_refused() {
        let f = fx();
        for (rel, why) in [
            ("", "home itself"),
            (".claude", "contains detected data"),
            (".claude/projects/p", "inside detected data"),
            ("/etc", "outside home"),
            ("missing", "does not exist"),
            ("relative", "not absolute"),
        ] {
            let path = if rel == "relative" {
                "relative/dir".to_owned()
            } else if rel.is_empty() {
                f.home.to_string_lossy().into_owned()
            } else {
                f.abs(rel).to_string_lossy().into_owned()
            };
            assert!(
                f.engine
                    .add_user_rule(&path, UserRuleKindDto::Review, "", Some(f.ctx()))
                    .is_err(),
                "{why}: {path} accepted"
            );
        }
        fs::create_dir_all(f.home.join(".ssh/old")).expect("mkdir");
        assert!(
            f.add(".ssh/old", UserRuleKindDto::Review).is_err(),
            "credential component"
        );
        #[cfg(unix)] // Unix symlinks; Windows links need extra privileges.
        {
            std::os::unix::fs::symlink(f.home.join("old-builds"), f.home.join("link"))
                .expect("symlink");
            assert!(f.add("link", UserRuleKindDto::Review).is_err(), "link");
        }
        f.add("old-builds", UserRuleKindDto::Review).expect("valid");
        assert!(
            f.add("old-builds/app", UserRuleKindDto::Review).is_err(),
            "overlaps another rule"
        );
        assert!(f.engine.list_user_rules().expect("list").len() == 1);
    }

    // Needs the quarantine store, which Windows does not support yet (see PLATFORM_SUPPORT).
    #[cfg(unix)]
    #[test]
    fn review_rule_item_is_detected_offered_with_ack_and_quarantined() {
        let f = fx();
        let rule = f.add("old-builds", UserRuleKindDto::Review).expect("add");
        // Detection shows it as a low-risk review item.
        let p = f.engine.prepare_discovery(Some(f.ctx())).expect("prepare");
        let mut report = None;
        f.engine.run_discovery(p, |e| {
            if let Some(r) = e.report {
                report = Some(r);
            }
            true
        });
        let rep = report.expect("report");
        let item = rep
            .apps
            .iter()
            .flat_map(|a| a.resources.iter())
            .find(|r| crate::test_support::path_ends_with(&r.path, "old-builds"))
            .expect("rule item");
        assert_eq!(item.classification, ClassificationDto::ReviewRequired);
        assert!(
            !item.cleanup_eligible,
            "review items are never eligible without approval"
        );

        // Cleanup offers it, unselected, requiring acknowledgement.
        let prev = f
            .engine
            .prepare_cleanup_preview(Some(f.ctx()))
            .expect("preview");
        let c = prev
            .candidates
            .iter()
            .find(|c| crate::test_support::path_ends_with(&c.path, "old-builds"))
            .expect("candidate");
        assert!(
            c.requires_acknowledgement && !c.selected_by_default && c.blockers.is_empty(),
            "{:?}",
            c.blockers
        );
        let approval = CleanupApprovalDto {
            preview_id: prev.preview_id,
            item_ids: vec![c.id],
            acknowledged_ids: vec![c.id],
            understands_quarantine_is_not_backup: true,
        };
        let job = f.engine.approve_cleanup(&approval).expect("approve");
        let mut last = None;
        f.engine.run_cleanup(job, |e| {
            last = Some(e);
            true
        });
        assert_eq!(last.expect("done").quarantined_count, 1);
        assert!(!f.home.join("old-builds").exists());
        assert!(f.home.join("Documents/thesis.docx").exists());
        f.engine.delete_user_rule(rule.id).expect("delete");
    }

    // Needs the quarantine store, which Windows does not support yet (see PLATFORM_SUPPORT).
    #[cfg(unix)]
    #[test]
    fn protect_rule_added_after_approval_stops_the_move() {
        let f = fx();
        let prev = f
            .engine
            .prepare_cleanup_preview(Some(f.ctx()))
            .expect("preview");
        let cache = prev
            .candidates
            .iter()
            .find(|c| crate::test_support::path_ends_with(&c.path, ".claude/cache"))
            .expect("cache");
        let job = f
            .engine
            .approve_cleanup(&CleanupApprovalDto {
                preview_id: prev.preview_id,
                item_ids: vec![cache.id],
                acknowledged_ids: vec![],
                understands_quarantine_is_not_backup: true,
            })
            .expect("approve");
        // The user protects ~/.claude after approving, before the move runs.
        f.add(".claude", UserRuleKindDto::Protect).expect("protect");
        let mut events = Vec::new();
        f.engine.run_cleanup(job, |e| {
            events.push(e);
            true
        });
        let item = events
            .iter()
            .find(|e| e.candidate_id.is_some())
            .expect("item event");
        assert!(
            item.detail
                .as_deref()
                .unwrap_or_default()
                .contains("classification changed"),
            "{:?}",
            item.detail
        );
        assert!(
            f.home.join(".claude/cache/changelog.md").exists(),
            "nothing moved"
        );

        // And it is no longer offered afterwards.
        let prev = f
            .engine
            .prepare_cleanup_preview(Some(f.ctx()))
            .expect("preview");
        assert!(prev
            .candidates
            .iter()
            .all(|c| !crate::test_support::path_ends_with(&c.path, ".claude/cache")));
    }

    #[test]
    fn protect_rules_accept_any_absolute_path() {
        let f = fx();
        f.add("/", UserRuleKindDto::Protect)
            .expect("protect everything is allowed");
        assert!(f
            .engine
            .add_user_rule("relative", UserRuleKindDto::Protect, "", Some(f.ctx()))
            .is_err());
        assert!(f
            .engine
            .add_user_rule("/a/../b", UserRuleKindDto::Protect, "", Some(f.ctx()))
            .is_err());
        let prev = f
            .engine
            .prepare_cleanup_preview(Some(f.ctx()))
            .expect("preview");
        assert!(
            prev.candidates.is_empty(),
            "a protect rule on / disables all cleanup"
        );
    }
}
