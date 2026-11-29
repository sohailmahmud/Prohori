//! Claude Code (Anthropic).
//!
//! Evidence reviewed 2026-11-29 against official documentation:
//! - <https://code.claude.com/docs/en/claude-directory> (contents of `~/.claude`,
//!   what to keep, what the `cleanupPeriodDays` sweep removes, legacy dirs)
//! - <https://code.claude.com/docs/en/authentication> (credentials per OS)
//! - <https://code.claude.com/docs/en/setup> (native installer locations)
//!
//! Policy: everything the docs say to keep, and all AI session data, is
//! Protected. Data Claude Code sweeps or manages itself is ReviewRequired
//! (Claude Code's own retention is the safer remover). Only `cache/`, documented
//! as refreshed automatically, is VerifiedDisposable. Undocumented names are Unknown.

use prohori_core::{
    Classification::{Protected, ReviewRequired, VerifiedDisposable},
    Confidence::{self, High},
    EvidenceKind::OfficialDocumentation as Docs,
    ResourceCategory as Cat,
    RiskLevel::{Critical, High as HighRisk, Low, Medium},
};
use prohori_platform::TargetOs;

use crate::rules::{
    Expect, NameMatch::Exact, RootSpec, Rule, child_names, inspect_file, inspect_root, rule,
};
use crate::{DetectContext, DetectedApplication, Detector, DetectorManifest};

const DIR_DOC: &str = "https://code.claude.com/docs/en/claude-directory";
const AUTH_DOC: &str = "https://code.claude.com/docs/en/authentication";
const SETUP_DOC: &str = "https://code.claude.com/docs/en/setup";

static MANIFEST: DetectorManifest = DetectorManifest {
    id: "anthropic.claude-code",
    display_name: "Claude Code",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[DIR_DOC, AUTH_DOC, SETUP_DOC],
    process_names: &["claude"],
};

macro_rules! r {
    ($name:literal, $exp:ident, $cat:ident, $class:ident, $risk:ident, $summary:literal) => {
        rule(
            Exact($name),
            Expect::$exp,
            Cat::$cat,
            $class,
            $risk,
            High,
            Docs,
            $summary,
            Some(DIR_DOC),
        )
    };
}

/// Children of `~/.claude` (or `$CLAUDE_CONFIG_DIR`).
static CONFIG_RULES: &[Rule] = &[
    // Credentials and account state: "Don't delete".
    rule(
        Exact(".credentials.json"),
        Expect::File,
        Cat::Credentials,
        Protected,
        Critical,
        High,
        Docs,
        "Login credentials (Linux, Windows; macOS fallback when the Keychain is unavailable). Deleting it signs you out.",
        Some(AUTH_DOC),
    ),
    r!(
        ".claude.json",
        File,
        Credentials,
        Protected,
        Critical,
        "Account details, per-project trust decisions, personal MCP servers (here because CLAUDE_CONFIG_DIR is set). Docs: don't delete."
    ),
    r!(
        "settings.json",
        File,
        Configuration,
        Protected,
        HighRisk,
        "User settings: permissions, hooks, model, environment. Docs: don't delete."
    ),
    r!(
        "CLAUDE.md",
        File,
        UserContent,
        Protected,
        HighRisk,
        "Your global instruction file."
    ),
    r!(
        "keybindings.json",
        File,
        Configuration,
        Protected,
        Medium,
        "Custom keyboard shortcuts."
    ),
    r!(
        "themes",
        Dir,
        Configuration,
        Protected,
        Medium,
        "Custom colour themes."
    ),
    r!(
        "rules",
        Dir,
        UserContent,
        Protected,
        HighRisk,
        "Global rules you authored."
    ),
    r!(
        "skills",
        Dir,
        UserContent,
        Protected,
        HighRisk,
        "Global skills you authored."
    ),
    r!(
        "commands",
        Dir,
        UserContent,
        Protected,
        HighRisk,
        "Global slash commands you authored."
    ),
    r!(
        "agents",
        Dir,
        UserContent,
        Protected,
        HighRisk,
        "Global subagent definitions you authored."
    ),
    r!(
        "workflows",
        Dir,
        UserContent,
        Protected,
        HighRisk,
        "Global workflows you authored."
    ),
    r!(
        "output-styles",
        Dir,
        UserContent,
        Protected,
        Medium,
        "Custom output styles."
    ),
    r!(
        "agent-memory",
        Dir,
        AiSessions,
        Protected,
        HighRisk,
        "Subagent memory. Docs: keep."
    ),
    r!(
        "jobs",
        Dir,
        ApplicationState,
        Protected,
        HighRisk,
        "Background session state. Docs: keep."
    ),
    r!(
        "daemon",
        Dir,
        ApplicationState,
        Protected,
        HighRisk,
        "Background session state. Docs: keep."
    ),
    r!(
        "plugins",
        Dir,
        Extensions,
        Protected,
        HighRisk,
        "Installed plugins and marketplaces, managed by `claude plugin`. Docs: don't delete."
    ),
    // AI sessions and user content (protected by Prohori policy even where Claude Code ages them out).
    r!(
        "projects",
        Dir,
        AiSessions,
        Protected,
        Critical,
        "Conversation transcripts, subagent transcripts and per-project auto memory. Claude Code ages transcripts out after cleanupPeriodDays; use `claude purge` for a project."
    ),
    r!(
        "history.jsonl",
        File,
        AiSessions,
        Protected,
        HighRisk,
        "Prompt history (up-arrow, Ctrl+R). Not swept by Claude Code."
    ),
    r!(
        "file-history",
        Dir,
        UserContent,
        Protected,
        HighRisk,
        "Pre-edit snapshots used by /rewind."
    ),
    r!(
        "plans",
        Dir,
        UserContent,
        Protected,
        HighRisk,
        "Plan-mode plan files."
    ),
    r!(
        "uploads",
        Dir,
        UserContent,
        Protected,
        HighRisk,
        "Files attached from web or mobile sessions."
    ),
    r!(
        "dev-mods",
        Dir,
        UserContent,
        Protected,
        Medium,
        "Mods written during sessions."
    ),
    r!(
        "tasks",
        Dir,
        AiSessions,
        Protected,
        Medium,
        "Task lists, one directory per list."
    ),
    r!(
        "paste-cache",
        Dir,
        UserContent,
        Protected,
        HighRisk,
        "Contents of large pastes; may contain secrets. Swept by Claude Code after cleanupPeriodDays."
    ),
    r!(
        "backups",
        Dir,
        Credentials,
        Protected,
        HighRisk,
        "Earlier copies of ~/.claude.json (account details). Claude Code keeps the five newest."
    ),
    // Managed by Claude Code itself: review only.
    r!(
        "debug",
        Dir,
        Logs,
        ReviewRequired,
        Low,
        "Per-session debug logs written while debug logging is on. Swept after cleanupPeriodDays."
    ),
    r!(
        "session-env",
        Dir,
        ApplicationState,
        ReviewRequired,
        Low,
        "Per-session environment metadata. Swept after cleanupPeriodDays."
    ),
    r!(
        "shell-snapshots",
        Dir,
        ApplicationState,
        ReviewRequired,
        Low,
        "Shell state for the Bash tool. Removed on clean exit; leftovers swept after a crash."
    ),
    r!(
        "sessions",
        Dir,
        ApplicationState,
        ReviewRequired,
        HighRisk,
        "One small file per running session, removed on exit. Do not remove while Claude Code runs."
    ),
    r!(
        "image-cache",
        Dir,
        Cache,
        ReviewRequired,
        Low,
        "Images saved by older versions. Swept after cleanupPeriodDays."
    ),
    r!(
        "feedback-bundles",
        Dir,
        Logs,
        ReviewRequired,
        Low,
        "/feedback archives. Swept after cleanupPeriodDays."
    ),
    r!(
        "feedback",
        Dir,
        Logs,
        ReviewRequired,
        Low,
        "Drafted feedback. Swept after cleanupPeriodDays."
    ),
    r!(
        "usage-data",
        Dir,
        ApplicationState,
        ReviewRequired,
        Low,
        "/insights reports. Swept after cleanupPeriodDays."
    ),
    r!(
        "seed-admin",
        Dir,
        ApplicationState,
        ReviewRequired,
        Medium,
        "Scratch git directories for uploads; removed when the upload ends."
    ),
    r!(
        "stats-cache.json",
        File,
        Cache,
        ReviewRequired,
        Low,
        "Totals shown by /usage. Not swept."
    ),
    r!(
        "remote-settings.json",
        File,
        Configuration,
        ReviewRequired,
        Medium,
        "Cached server-managed settings, re-fetched on next launch."
    ),
    r!(
        "policy-limits.json",
        File,
        Configuration,
        ReviewRequired,
        Medium,
        "Cached policy settings, refreshed automatically."
    ),
    r!(
        "policy-limits.stamp.json",
        File,
        Configuration,
        ReviewRequired,
        Medium,
        "Timestamp for cached policy settings."
    ),
    r!(
        "todos",
        Dir,
        ApplicationState,
        ReviewRequired,
        Low,
        "Legacy directory from older versions, no longer written. Claude Code's sweep removes it."
    ),
    r!(
        "statsig",
        Dir,
        Cache,
        ReviewRequired,
        Low,
        "Legacy directory from older versions, no longer written. Claude Code's sweep removes it."
    ),
    r!(
        "logs",
        Dir,
        Logs,
        ReviewRequired,
        Low,
        "Legacy directory from older versions, no longer written. Claude Code's sweep removes it."
    ),
    // Documented as regenerated.
    r!(
        "cache",
        Dir,
        Cache,
        VerifiedDisposable,
        Low,
        "Cached changelog for /release-notes, refreshed in the background."
    ),
];

static STANDALONE_STATE: Rule = rule(
    Exact(".claude.json"),
    Expect::File,
    Cat::Credentials,
    Protected,
    Critical,
    High,
    Docs,
    "Account details, per-project trust decisions, personal MCP servers and UI toggles. Docs: don't delete.",
    Some(DIR_DOC),
);

static INSTALL_RULES: &[Rule] = &[rule(
    Exact("versions"),
    Expect::Dir,
    Cat::Installation,
    ReviewRequired,
    HighRisk,
    High,
    Docs,
    "Native installer versions. The installer keeps the active and two newest versions and deletes the rest itself; removing the active version breaks the `claude` command.",
    Some(SETUP_DOC),
)];

pub struct ClaudeCode;

impl Detector for ClaudeCode {
    fn manifest(&self) -> &'static DetectorManifest {
        &MANIFEST
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let custom = ctx.env.path_var("CLAUDE_CONFIG_DIR");
        let mut notes = Vec::new();
        let config_dir = match &custom {
            Some(p) => {
                notes.push("CLAUDE_CONFIG_DIR is set; using it instead of ~/.claude.".to_owned());
                p.clone()
            }
            None => home.join(".claude"),
        };
        let mut locations = Vec::new();
        let mut resources = Vec::new();

        let (loc, res) = inspect_root(&RootSpec {
            label: "Configuration and session data",
            path: config_dir,
            rules: CONFIG_RULES,
            unmatched: "Not described in Claude Code's documentation; inspection only.",
            home: Some(home.as_path()),
            report_unmatched: true,
        });
        locations.push(loc);
        resources.extend(res);

        if custom.is_none() {
            let (loc, res) = inspect_file(
                "Account state",
                &home.join(".claude.json"),
                &STANDALONE_STATE,
            );
            locations.push(loc);
            resources.extend(res);
        }

        // Windows path per the documented uninstall steps (%USERPROFILE%\.local\share\claude).
        let install_dir = home.join(".local").join("share").join("claude");
        let (loc, res) = inspect_root(&RootSpec {
            label: "Native installation",
            path: install_dir.clone(),
            rules: INSTALL_RULES,
            unmatched: "Part of the native installation but not described in the documentation; inspection only.",
            home: Some(home.as_path()),
            report_unmatched: true,
        });
        locations.push(loc);
        resources.extend(res);

        let app_versions: Vec<String> = child_names(&install_dir.join("versions"))
            .into_iter()
            .filter(|n| n.starts_with(|c: char| c.is_ascii_digit()))
            .collect();
        if app_versions.is_empty() {
            notes.push("Installed version not determined (no native-installer versions found; npm installs are not inspected).".to_owned());
        }
        if ctx.env.os == TargetOs::MacOs {
            notes.push("On macOS, login credentials are normally in the Keychain, which Prohori does not inspect.".to_owned());
        }

        if resources.is_empty() {
            return None;
        }
        Some(DetectedApplication {
            detector_id: MANIFEST.id,
            display_name: MANIFEST.display_name,
            detector_version: MANIFEST.version,
            confidence: Confidence::High,
            app_versions,
            locations,
            resources,
            notes,
        })
    }
}
