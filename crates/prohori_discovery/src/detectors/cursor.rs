//! Cursor (Anysphere).
//!
//! Evidence reviewed 2026-11-29. **No official documentation of Cursor's data
//! directories was found.** Locations follow the VS Code-style user data
//! directory reported by the community; users report that deleting the
//! `state.vscdb` databases under `User/` loses chat history:
//! - <https://forum.cursor.com/t/deleting-global-state-vscdb-causes-infinite-loading-chat-in-projects-history-not-recoverable-without-corrupted-backup/153220>
//! - <https://forum.cursor.com/t/best-practices-with-state-vscdb-and-state-vscdb-backup-in-cursor/156848>
//!
//! Policy: community evidence can justify *protecting* data but never marking it
//! disposable. `User/` and `~/.cursor/projects` are Protected; everything else
//! is Unknown. Cursor may be started with `--user-data-dir`, which Prohori cannot see.

use prohori_core::{
    Classification::Protected,
    Confidence::{self, Medium as MediumConf},
    EvidenceKind::{CommunityReport, ProhoriPolicy},
    ResourceCategory as Cat,
    RiskLevel::{Critical, High as HighRisk},
};
use prohori_platform::TargetOs;

use crate::rules::{Expect, NameMatch::Exact, RootSpec, Rule, inspect_root, rule};
use crate::{DetectContext, DetectedApplication, Detector, DetectorManifest};

const FORUM_STATE: &str = "https://forum.cursor.com/t/deleting-global-state-vscdb-causes-infinite-loading-chat-in-projects-history-not-recoverable-without-corrupted-backup/153220";
const FORUM_BEST: &str = "https://forum.cursor.com/t/best-practices-with-state-vscdb-and-state-vscdb-backup-in-cursor/156848";

static MANIFEST: DetectorManifest = DetectorManifest {
    id: "anysphere.cursor",
    display_name: "Cursor",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[FORUM_STATE, FORUM_BEST],
    process_names: &["cursor"],
};

static USER_DATA_RULES: &[Rule] = &[rule(
    Exact("User"),
    Expect::Dir,
    Cat::AiSessions,
    Protected,
    Critical,
    MediumConf,
    CommunityReport,
    "Settings plus globalStorage and workspaceStorage databases (state.vscdb) that hold chat history. Users report that deleting them loses chat history.",
    Some(FORUM_STATE),
)];

static DOT_CURSOR_RULES: &[Rule] = &[
    rule(
        Exact("projects"),
        Expect::Dir,
        Cat::AiSessions,
        Protected,
        Critical,
        MediumConf,
        CommunityReport,
        "Per-project agent data, including agent transcripts according to user reports.",
        Some(FORUM_BEST),
    ),
    rule(
        Exact("mcp.json"),
        Expect::File,
        Cat::Configuration,
        Protected,
        HighRisk,
        MediumConf,
        ProhoriPolicy,
        "MCP server configuration; may reference credentials.",
        None,
    ),
    rule(
        Exact("argv.json"),
        Expect::File,
        Cat::Configuration,
        Protected,
        HighRisk,
        MediumConf,
        ProhoriPolicy,
        "Launch arguments configuration.",
        None,
    ),
];

pub struct Cursor;

impl Detector for Cursor {
    fn manifest(&self) -> &'static DetectorManifest {
        &MANIFEST
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let mut locations = Vec::new();
        let mut resources = Vec::new();
        if let Some(cfg) = &ctx.dirs.config {
            let (loc, res) = inspect_root(&RootSpec {
                label: "User data directory",
                path: cfg.join("Cursor"),
                rules: USER_DATA_RULES,
                unmatched: "Not documented by Cursor (often caches or logs, but unverified); inspection only.",
                home: Some(home.as_path()),
                report_unmatched: true,
            });
            locations.push(loc);
            resources.extend(res);
        }
        let (loc, res) = inspect_root(&RootSpec {
            label: "~/.cursor",
            path: home.join(".cursor"),
            rules: DOT_CURSOR_RULES,
            unmatched: "Not documented by Cursor (for example extensions); inspection only.",
            home: Some(home.as_path()),
            report_unmatched: true,
        });
        locations.push(loc);
        resources.extend(res);
        if resources.is_empty() {
            return None;
        }
        Some(DetectedApplication {
            detector_id: MANIFEST.id,
            display_name: MANIFEST.display_name,
            detector_version: MANIFEST.version,
            confidence: Confidence::Medium,
            app_versions: Vec::new(),
            locations,
            resources,
            notes: vec![
                "Cursor does not document its data directories; locations come from community reports.".to_owned(),
                "Installed version not determined.".to_owned(),
                "Data moved with --user-data-dir is not detected.".to_owned(),
            ],
        })
    }
}
