//! Gradle user home.
//!
//! Evidence reviewed 2026-11-29: <https://docs.gradle.org/current/userguide/directory_layout.html>
//! (`~/.gradle` or `C:\Users\<USERNAME>\.gradle`, `GRADLE_USER_HOME`; contents; "Gradle
//! automatically cleans its caches"; unused downloaded resources deleted after 30 days and
//! created ones after 7; unused wrapper distributions deleted). Proxy passwords in
//! `gradle.properties`: <https://developer.android.com/studio/intro/studio-config>.
//!
//! Gradle manages these itself, so nothing is "verified disposable". Caches and wrapper
//! distributions are low-risk review items (downloaded or recreated when needed). The daemon
//! registry and toolchain JDKs are higher risk and not offered.

use prohori_core::{
    Classification::{Protected, ReviewRequired},
    Confidence::{self, High},
    EvidenceKind::OfficialDocumentation as Docs,
    ResourceCategory as Cat, RiskLevel,
};
use prohori_platform::TargetOs;

use super::Collector;
use crate::rules::{Expect, NameMatch::Exact, RootSpec, Rule, rule};
use crate::{DetectContext, DetectedApplication, Detector, DetectorManifest};

const LAYOUT_DOC: &str = "https://docs.gradle.org/current/userguide/directory_layout.html";
const STUDIO_CONFIG_DOC: &str = "https://developer.android.com/studio/intro/studio-config";

static MANIFEST: DetectorManifest = DetectorManifest {
    id: "gradle.user-home",
    display_name: "Gradle",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[LAYOUT_DOC, STUDIO_CONFIG_DOC],
    // The Gradle daemon runs as `java`; any running Java process blocks cleanup.
    process_names: &["gradle", "gradlew", "java"],
};

static RULES: &[Rule] = &[
    rule(
        Exact("caches"),
        Expect::Dir,
        Cat::Cache,
        ReviewRequired,
        RiskLevel::Low,
        High,
        Docs,
        "Dependency and build caches. Gradle cleans unused entries itself (30 days for downloads, 7 for locally created files) and downloads or recreates them when needed.",
        Some(LAYOUT_DOC),
    ),
    rule(
        Exact("wrapper"),
        Expect::Dir,
        Cat::Installation,
        ReviewRequired,
        RiskLevel::Low,
        High,
        Docs,
        "Gradle distributions downloaded by the Wrapper. Gradle deletes unused ones itself; a project's wrapper downloads its distribution again when needed.",
        Some(LAYOUT_DOC),
    ),
    rule(
        Exact("daemon"),
        Expect::Dir,
        Cat::Logs,
        ReviewRequired,
        RiskLevel::Medium,
        High,
        Docs,
        "Registry and logs of the Gradle Daemon. Not offered: a running daemon may be using it.",
        Some(LAYOUT_DOC),
    ),
    rule(
        Exact("jdks"),
        Expect::Dir,
        Cat::Installation,
        ReviewRequired,
        RiskLevel::Medium,
        High,
        Docs,
        "JDKs downloaded by toolchain support. Not offered: builds may depend on them.",
        Some(LAYOUT_DOC),
    ),
    rule(
        Exact("init.d"),
        Expect::Dir,
        Cat::UserContent,
        Protected,
        RiskLevel::High,
        High,
        Docs,
        "Your global initialization scripts.",
        Some(LAYOUT_DOC),
    ),
    rule(
        Exact("gradle.properties"),
        Expect::File,
        Cat::Credentials,
        Protected,
        RiskLevel::Critical,
        High,
        Docs,
        "Global Gradle properties; may contain credentials such as proxy passwords.",
        Some(STUDIO_CONFIG_DOC),
    ),
];

pub struct Gradle;

impl Detector for Gradle {
    fn manifest(&self) -> &'static DetectorManifest {
        &MANIFEST
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let mut notes = vec!["Gradle versions are not determined.".to_owned()];
        let root = match ctx.env.path_var("GRADLE_USER_HOME") {
            Some(p) => {
                notes.push("GRADLE_USER_HOME is set; using it.".into());
                p
            }
            None => home.join(".gradle"),
        };
        let mut c = Collector::default();
        c.root(&RootSpec {
            label: "Gradle user home",
            path: root,
            rules: RULES,
            unmatched: "Not described in Gradle's documentation (for example native or notifications); inspection only.",
            home: Some(home.as_path()),
            report_unmatched: true,
        });
        c.finish(&MANIFEST, Confidence::High, vec![], notes)
    }
}
