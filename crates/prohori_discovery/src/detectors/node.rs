//! Node.js package managers: npm, pnpm, Yarn (modern).
//!
//! Evidence reviewed 2026-11-29:
//! - npm: <https://docs.npmjs.com/cli/v10/commands/npm-cache> ("npm stores cache data in an
//!   opaque directory within the configured `cache`, named `_cacache`"; self-healing; "it should
//!   never be necessary to clear the cache for any reason other than reclaiming disk space";
//!   corrupt data is "refetched … automatically") and
//!   <https://docs.npmjs.com/cli/v10/configuring-npm/folders> (`~/.npm` on Posix,
//!   `%LocalAppData%/npm-cache` on Windows).
//! - pnpm: <https://pnpm.io/faq> ("<pnpm home>/store"; hard links from the store into
//!   `node_modules`) and <https://pnpm.io/cli/store> (`pnpm store prune` "is not harmful").
//!   Deleting the whole store is not documented, so the store is not offered.
//! - Yarn: <https://yarnpkg.com/configuration/yarnrc> (`globalFolder` default
//!   `${HOME}/.yarn/berry` holds the global and metadata caches; its layout is not documented).
//!   Yarn classic's default cache location is not documented and is not detected.

use prohori_core::{
    Classification::{ReviewRequired, VerifiedDisposable},
    Confidence::{self, High, Medium},
    EvidenceKind::OfficialDocumentation as Docs,
    ResourceCategory as Cat, RiskLevel,
};
use prohori_platform::TargetOs;

use super::Collector;
use crate::rules::{
    Expect,
    NameMatch::{Exact, Prefix},
    RootSpec, Rule, rule,
};
use crate::{DetectContext, DetectedApplication, Detector, DetectorManifest};

const NPM_CACHE_DOC: &str = "https://docs.npmjs.com/cli/v10/commands/npm-cache";
const NPM_FOLDERS_DOC: &str = "https://docs.npmjs.com/cli/v10/configuring-npm/folders";
const PNPM_FAQ: &str = "https://pnpm.io/faq";
const PNPM_STORE_DOC: &str = "https://pnpm.io/cli/store";
const YARNRC_DOC: &str = "https://yarnpkg.com/configuration/yarnrc";

static NPM: DetectorManifest = DetectorManifest {
    id: "npm.cli",
    display_name: "npm",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[NPM_CACHE_DOC, NPM_FOLDERS_DOC],
    process_names: &["npm", "npx"],
};

static NPM_RULES: &[Rule] = &[rule(
    Exact("_cacache"),
    Expect::Dir,
    Cat::Cache,
    VerifiedDisposable,
    RiskLevel::Low,
    High,
    Docs,
    "npm's package cache. npm documents it as self-healing and says clearing it is only ever needed to reclaim disk space; packages are fetched again when needed.",
    Some(NPM_CACHE_DOC),
)];

pub struct Npm;

impl Detector for Npm {
    fn manifest(&self) -> &'static DetectorManifest {
        &NPM
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let root = match ctx.env.os {
            TargetOs::Windows => ctx.dirs.data.as_ref()?.join("npm-cache"),
            _ => home.join(".npm"),
        };
        let mut c = Collector::default();
        c.root(&RootSpec {
            label: "npm cache",
            path: root,
            rules: NPM_RULES,
            unmatched: "Not described in npm's documentation (for example _logs or _npx); inspection only.",
            home: Some(home.as_path()),
            report_unmatched: true,
        });
        c.finish(
            &NPM,
            Confidence::High,
            vec![],
            vec![
                "A cache location set in .npmrc or npm_config_cache is not detected.".into(),
                "Installed version not determined.".into(),
            ],
        )
    }
}

static PNPM: DetectorManifest = DetectorManifest {
    id: "pnpm.cli",
    display_name: "pnpm",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[PNPM_FAQ, PNPM_STORE_DOC],
    process_names: &["pnpm"],
};

static PNPM_STORE_RULES: &[Rule] = &[rule(
    Prefix("v"),
    Expect::Dir,
    Cat::Cache,
    ReviewRequired,
    RiskLevel::Medium,
    Medium,
    Docs,
    "pnpm's content-addressable store. Projects hard-link into it, so moving it may free little space. pnpm documents `pnpm store prune` as harmless; deleting the store is not documented. Use `pnpm store prune`.",
    Some(PNPM_STORE_DOC),
)];

pub struct Pnpm;

impl Detector for Pnpm {
    fn manifest(&self) -> &'static DetectorManifest {
        &PNPM
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        // Only the documented "<pnpm home>/store" via PNPM_HOME; per-OS defaults are not documented.
        let pnpm_home = ctx.env.path_var("PNPM_HOME")?;
        let mut c = Collector::default();
        c.root(&RootSpec {
            label: "pnpm store (PNPM_HOME/store)",
            path: pnpm_home.join("store"),
            rules: PNPM_STORE_RULES,
            unmatched: "Not described in pnpm's documentation; inspection only.",
            home: Some(home.as_path()),
            report_unmatched: true,
        });
        c.finish(
            &PNPM,
            Confidence::Medium,
            vec![],
            vec![
                "Stores outside PNPM_HOME (for example set with store-dir) are not detected."
                    .into(),
            ],
        )
    }
}

static YARN: DetectorManifest = DetectorManifest {
    id: "yarnpkg.berry",
    display_name: "Yarn",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[YARNRC_DOC],
    process_names: &["yarn"],
};

pub struct Yarn;

impl Detector for Yarn {
    fn manifest(&self) -> &'static DetectorManifest {
        &YARN
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let mut c = Collector::default();
        c.root(&RootSpec {
            label: "Yarn global folder (~/.yarn/berry)",
            path: home.join(".yarn").join("berry"),
            rules: &[],
            unmatched: "Part of Yarn's global folder (global and metadata caches). Its layout is not documented; inspection only.",
            home: Some(home.as_path()),
            report_unmatched: true,
        });
        c.finish(
            &YARN,
            Confidence::High,
            vec![],
            vec!["Yarn classic (v1) caches are not detected: their default location is not documented.".into()],
        )
    }
}
