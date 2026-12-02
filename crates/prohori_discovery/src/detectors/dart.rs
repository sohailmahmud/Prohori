//! Dart and Flutter pub system cache.
//!
//! Evidence reviewed 2026-11-29 against official documentation:
//! - <https://dart.dev/tools/pub/environment-variables>: `$HOME/.pub-cache` (macOS, Linux),
//!   `%LOCALAPPDATA%\Pub\Cache` (Windows); `PUB_CACHE` overrides it.
//! - <https://dart.dev/tools/pub/cmd/pub-cache>: "You can empty the entire system cache to
//!   reclaim extra disk space" (`dart pub cache clean`); older SDKs: "manually delete the
//!   `PUB_CACHE` folder".
//! - <https://dart.dev/tools/pub/cmd/pub-get>: downloaded dependencies are stored in the system
//!   cache and fetched again when missing.
//! - <https://dart.dev/tools/pub/cmd/pub-global>: `bin/` holds globally activated executables.
//!
//! Subfolder names other than `bin` are not documented. `hosted` and `git` are downloaded
//! packages (part of the documented, clearable cache) and are low-risk review items; global
//! tools are protected.

use prohori_core::{
    Classification::{Protected, ReviewRequired},
    Confidence::{self, High},
    EvidenceKind::{OfficialDocumentation as Docs, ProhoriPolicy},
    ResourceCategory as Cat, RiskLevel,
};
use prohori_platform::TargetOs;

use super::Collector;
use crate::rules::{Expect, NameMatch::Exact, RootSpec, Rule, rule};
use crate::{DetectContext, DetectedApplication, Detector, DetectorManifest};

const CACHE_DOC: &str = "https://dart.dev/tools/pub/cmd/pub-cache";
const ENV_DOC: &str = "https://dart.dev/tools/pub/environment-variables";
const GLOBAL_DOC: &str = "https://dart.dev/tools/pub/cmd/pub-global";

static MANIFEST: DetectorManifest = DetectorManifest {
    id: "dart.pub-cache",
    display_name: "Dart & Flutter (pub cache)",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[ENV_DOC, CACHE_DOC, GLOBAL_DOC],
    process_names: &["dart", "flutter"],
};

static RULES: &[Rule] = &[
    rule(
        Exact("bin"),
        Expect::Dir,
        Cat::Installation,
        Protected,
        RiskLevel::High,
        High,
        Docs,
        "Executables of globally activated packages (`dart pub global activate`), usually on your PATH.",
        Some(GLOBAL_DOC),
    ),
    rule(
        Exact("global_packages"),
        Expect::Dir,
        Cat::Installation,
        Protected,
        RiskLevel::High,
        High,
        ProhoriPolicy,
        "Globally activated packages. Removing them removes your `dart pub global` tools.",
        Some(GLOBAL_DOC),
    ),
    rule(
        Exact("hosted"),
        Expect::Dir,
        Cat::Cache,
        ReviewRequired,
        RiskLevel::Low,
        High,
        Docs,
        "Packages downloaded from pub.dev and other package hosts. Dart documents emptying the system cache to reclaim disk space (`dart pub cache clean`); `dart pub get` downloads missing packages again.",
        Some(CACHE_DOC),
    ),
    rule(
        Exact("git"),
        Expect::Dir,
        Cat::Cache,
        ReviewRequired,
        RiskLevel::Low,
        High,
        Docs,
        "Git dependencies cloned by pub. Dart documents emptying the system cache to reclaim disk space; `dart pub get` fetches them again.",
        Some(CACHE_DOC),
    ),
];

pub struct DartPubCache;

impl Detector for DartPubCache {
    fn manifest(&self) -> &'static DetectorManifest {
        &MANIFEST
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let mut notes = vec!["Installed Dart and Flutter versions are not determined.".to_owned()];
        let root = match ctx.env.path_var("PUB_CACHE") {
            Some(p) => {
                notes.push("PUB_CACHE is set; using it.".into());
                p
            }
            None => match ctx.env.os {
                TargetOs::Windows => ctx.dirs.data.as_ref()?.join("Pub").join("Cache"),
                _ => home.join(".pub-cache"),
            },
        };
        let mut c = Collector::default();
        c.root(&RootSpec {
            label: "pub system cache",
            path: root,
            rules: RULES,
            unmatched: "Not described in Dart's documentation; inspection only.",
            home: Some(home.as_path()),
            report_unmatched: true,
        });
        c.finish(&MANIFEST, Confidence::High, vec![], notes)
    }
}
