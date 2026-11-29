//! OpenAI Codex CLI.
//!
//! Evidence reviewed 2026-11-29 against official documentation (the
//! developers.openai.com/codex pages now redirect to learn.chatgpt.com):
//! - <https://learn.chatgpt.com/docs/config-file/config-advanced> (CODEX_HOME contents:
//!   config.toml, profile configs, auth.json, history.jsonl, hooks.json)
//! - <https://learn.chatgpt.com/docs/config-file/environment-variables> (CODEX_HOME holds
//!   config, auth, logs, sessions, skills, standalone package metadata;
//!   `packages/standalone`; CODEX_SQLITE_HOME)
//! - <https://learn.chatgpt.com/docs/auth> (auth.json contains access tokens)
//!
//! The docs do not say any file is safe to delete, and do not document the
//! layout of `sessions/` or the default log location. Nothing is VerifiedDisposable.

use prohori_core::{
    Classification::{Protected, ReviewRequired},
    Confidence::{self, High, Medium as MediumConf},
    EvidenceKind::OfficialDocumentation as Docs,
    ResourceCategory as Cat,
    RiskLevel::{Critical, High as HighRisk},
};
use prohori_platform::TargetOs;

use crate::rules::{
    Expect,
    NameMatch::{Exact, Suffix},
    RootSpec, Rule, inspect_root, rule,
};
use crate::{DetectContext, DetectedApplication, Detector, DetectorManifest};

const ADV: &str = "https://learn.chatgpt.com/docs/config-file/config-advanced";
const ENV: &str = "https://learn.chatgpt.com/docs/config-file/environment-variables";
const AUTH: &str = "https://learn.chatgpt.com/docs/auth";

static MANIFEST: DetectorManifest = DetectorManifest {
    id: "openai.codex-cli",
    display_name: "OpenAI Codex CLI",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[ADV, ENV, AUTH],
    process_names: &["codex"],
};

static RULES: &[Rule] = &[
    rule(
        Exact("auth.json"),
        Expect::File,
        Cat::Credentials,
        Protected,
        Critical,
        High,
        Docs,
        "Cached login with access tokens (file-based credential storage). Treat like a password.",
        Some(AUTH),
    ),
    rule(
        Exact("config.toml"),
        Expect::File,
        Cat::Configuration,
        Protected,
        HighRisk,
        High,
        Docs,
        "User configuration.",
        Some(ADV),
    ),
    rule(
        Suffix(".config.toml"),
        Expect::File,
        Cat::Configuration,
        Protected,
        HighRisk,
        High,
        Docs,
        "Configuration profile selected with --profile.",
        Some(ADV),
    ),
    rule(
        Exact("hooks.json"),
        Expect::File,
        Cat::Configuration,
        Protected,
        HighRisk,
        High,
        Docs,
        "User hooks.",
        Some(ADV),
    ),
    rule(
        Exact("history.jsonl"),
        Expect::File,
        Cat::AiSessions,
        Protected,
        HighRisk,
        High,
        Docs,
        "Persisted session history. Size can be capped with history.max_bytes; disable with [history] persistence = \"none\".",
        Some(ADV),
    ),
    rule(
        Exact("sessions"),
        Expect::Dir,
        Cat::AiSessions,
        Protected,
        Critical,
        High,
        Docs,
        "Session data. Listed as Codex state; its layout and retention are not documented.",
        Some(ENV),
    ),
    rule(
        Exact("skills"),
        Expect::Dir,
        Cat::UserContent,
        Protected,
        HighRisk,
        High,
        Docs,
        "Skills stored in CODEX_HOME.",
        Some(ENV),
    ),
    rule(
        Exact("packages"),
        Expect::Dir,
        Cat::Installation,
        ReviewRequired,
        HighRisk,
        High,
        Docs,
        "Standalone package cache (packages/standalone). Removing it may break a standalone installation.",
        Some(ENV),
    ),
];

pub struct Codex;

impl Detector for Codex {
    fn manifest(&self) -> &'static DetectorManifest {
        &MANIFEST
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let mut notes = vec!["Installed version not determined.".to_owned()];
        let (root, confidence) = match ctx.env.path_var("CODEX_HOME") {
            Some(p) => {
                notes.push("CODEX_HOME is set; using it instead of ~/.codex.".to_owned());
                (p, Confidence::High)
            }
            // The docs give `~/.codex` without a Windows-specific path.
            None if ctx.env.os == TargetOs::Windows => (home.join(".codex"), MediumConf),
            None => (home.join(".codex"), Confidence::High),
        };
        let mut locations = Vec::new();
        let mut resources = Vec::new();
        let (loc, res) = inspect_root(&RootSpec {
            label: "CODEX_HOME",
            path: root.clone(),
            rules: RULES,
            unmatched: "Not described in Codex documentation (may be logs, caches or SQLite state); inspection only.",
            home: Some(home.as_path()),
            report_unmatched: true,
        });
        locations.push(loc);
        resources.extend(res);

        if let Some(sqlite) = ctx.env.path_var("CODEX_SQLITE_HOME").filter(|p| *p != root) {
            let (loc, res) = inspect_root(&RootSpec {
                label: "SQLite state (CODEX_SQLITE_HOME)",
                path: sqlite,
                rules: &[],
                unmatched: "Codex SQLite-backed state; file names are not documented. Inspection only.",
                home: Some(home.as_path()),
                report_unmatched: true,
            });
            locations.push(loc);
            resources.extend(res);
        }
        if ctx.env.os == TargetOs::Windows {
            notes
                .push("Windows location inferred from the documented ~/.codex default.".to_owned());
        }
        if resources.is_empty() {
            return None;
        }
        Some(DetectedApplication {
            detector_id: MANIFEST.id,
            display_name: MANIFEST.display_name,
            detector_version: MANIFEST.version,
            confidence,
            app_versions: Vec::new(),
            locations,
            resources,
            notes,
        })
    }
}
