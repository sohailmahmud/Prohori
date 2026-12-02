//! Folders the user put up for review with a review rule (ADR-0014).
//!
//! Each rule's path is reported as one resource: "needs review", low risk,
//! evidence kind `UserRule`. It is never verified-disposable. The classifier then
//! applies its content check, and `apply_user_rules` protects it if it overlaps
//! any other detected data or passes through a credential-like name.
//!
//! Only plain files and folders strictly inside the home folder are reported;
//! links, missing paths and anything at or above home are not.

use prohori_core::{
    Classification, Confidence, EntryKind, Evidence, EvidenceKind, Resource, ResourceCategory,
    RiskLevel, UserRuleKind,
};
use prohori_filesystem::entry_meta;
use prohori_platform::TargetOs;

use crate::rules::at_or_above_home;
use crate::{
    DetectContext, DetectedApplication, Detector, DetectorManifest, LocationReport, LocationStatus,
};

static MANIFEST: DetectorManifest = DetectorManifest {
    id: "prohori.user-rules",
    display_name: "Your review rules",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[],
    process_names: &[],
};

pub struct UserReviewRules;

impl Detector for UserReviewRules {
    fn manifest(&self) -> &'static DetectorManifest {
        &MANIFEST
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let mut locations = Vec::new();
        let mut resources = Vec::new();
        for rule in ctx
            .user_rules
            .iter()
            .filter(|r| r.kind == UserRuleKind::Review)
        {
            let report = |status| LocationReport {
                label: if rule.note.is_empty() {
                    "Review rule".to_owned()
                } else {
                    rule.note.clone()
                },
                path: rule.path.clone(),
                status,
            };
            if !rule.path.is_absolute()
                || !rule.path.starts_with(home)
                || at_or_above_home(&rule.path, Some(home))
            {
                locations.push(report(LocationStatus::NotInspected(
                    "review rules must point inside your home folder, not at it".into(),
                )));
                continue;
            }
            let meta = match entry_meta(&rule.path) {
                Ok(m) => m,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    locations.push(report(LocationStatus::Missing));
                    continue;
                }
                Err(e) => {
                    locations.push(report(LocationStatus::Inaccessible(e.to_string())));
                    continue;
                }
            };
            if !matches!(meta.kind, EntryKind::File | EntryKind::Directory) || meta.is_reparse_point
            {
                locations.push(report(LocationStatus::NotInspected(
                    "links and special files are not reviewed".into(),
                )));
                continue;
            }
            locations.push(report(LocationStatus::Present));
            let summary = if rule.note.is_empty() {
                "You added this for review. Prohori has no evidence about what it holds; check it before approving.".to_owned()
            } else {
                format!(
                    "You added this for review: {}. Prohori has no evidence about what it holds; check it before approving.",
                    rule.note
                )
            };
            resources.push(Resource {
                path: rule.path.clone(),
                kind: meta.kind,
                category: ResourceCategory::UserSelected,
                classification: Classification::ReviewRequired,
                risk: RiskLevel::Low,
                confidence: Confidence::High,
                evidence: Evidence {
                    kind: EvidenceKind::UserRule,
                    summary,
                    source_url: None,
                },
                policy_notes: Vec::new(),
            });
        }
        if locations.is_empty() {
            return None;
        }
        Some(DetectedApplication {
            detector_id: MANIFEST.id,
            display_name: MANIFEST.display_name,
            detector_version: MANIFEST.version,
            confidence: Confidence::High,
            app_versions: Vec::new(),
            locations,
            resources,
            notes: vec!["Rules you added in Automation. They can only put items up for review, never mark them disposable.".into()],
        })
    }
}
