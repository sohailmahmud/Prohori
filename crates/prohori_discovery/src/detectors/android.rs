//! Android SDK, emulator and Android Studio.
//!
//! Evidence reviewed 2026-11-29 against official documentation:
//! - <https://developer.android.com/tools/variables>: `ANDROID_HOME` (SDK), `ANDROID_USER_HOME`
//!   (default `$HOME/.android/`), AVD data under `$HOME/.android/avd/` or `ANDROID_AVD_HOME`.
//! - <https://developer.android.com/studio/intro/studio-config>: Windows SDK default
//!   `%USERPROFILE%\AppData\Local\Android\SDK`.
//! - <https://developer.android.com/studio/troubleshoot> ("Directories"): per-OS config,
//!   plugins, system (cache) and log folders named `AndroidStudio<version>`.
//!
//! The docs never say what is safe to delete. Emulators and SDK components are protected (product
//! policy). Android Studio's system/cache folders are higher-risk review items and are not offered.

use prohori_core::{
    Classification::{Protected, ReviewRequired},
    Confidence::{self, High},
    EvidenceKind::{OfficialDocumentation as Docs, ProhoriPolicy},
    ResourceCategory as Cat, RiskLevel,
};
use prohori_platform::TargetOs;

use super::Collector;
use crate::rules::{
    Expect,
    NameMatch::{Any, Exact, Prefix, Suffix},
    RootSpec, Rule, child_names, rule,
};
use crate::{DetectContext, DetectedApplication, Detector, DetectorManifest};

const VARS_DOC: &str = "https://developer.android.com/tools/variables";
const CONFIG_DOC: &str = "https://developer.android.com/studio/intro/studio-config";
const DIRS_DOC: &str = "https://developer.android.com/studio/troubleshoot";

static MANIFEST: DetectorManifest = DetectorManifest {
    id: "google.android",
    display_name: "Android SDK & Android Studio",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[VARS_DOC, CONFIG_DOC, DIRS_DOC],
    process_names: &[
        "studio",
        "studio.sh",
        "studio64.exe",
        "emulator",
        "adb",
        "java",
    ],
};

static USER_HOME_RULES: &[Rule] = &[rule(
    Exact("avd"),
    Expect::Dir,
    Cat::UserContent,
    Protected,
    RiskLevel::Critical,
    High,
    Docs,
    "Android Virtual Devices (emulator images and their data).",
    Some(VARS_DOC),
)];

static AVD_RULES: &[Rule] = &[
    rule(
        Suffix(".avd"),
        Expect::Dir,
        Cat::UserContent,
        Protected,
        RiskLevel::Critical,
        High,
        Docs,
        "An Android Virtual Device.",
        Some(VARS_DOC),
    ),
    rule(
        Suffix(".ini"),
        Expect::File,
        Cat::Configuration,
        Protected,
        RiskLevel::High,
        High,
        Docs,
        "An Android Virtual Device definition.",
        Some(VARS_DOC),
    ),
];

static SDK_RULES: &[Rule] = &[rule(
    Any,
    Expect::Any,
    Cat::Installation,
    Protected,
    RiskLevel::High,
    High,
    ProhoriPolicy,
    "Android SDK component. Prohori never offers SDK components; manage them with the SDK Manager.",
    Some(VARS_DOC),
)];

const STUDIO: &str = "AndroidStudio";

static STUDIO_CONFIG: &[Rule] = &[rule(
    Prefix(STUDIO),
    Expect::Dir,
    Cat::Configuration,
    Protected,
    RiskLevel::High,
    High,
    Docs,
    "Android Studio settings for this version (and, on macOS and Windows, its plugins).",
    Some(DIRS_DOC),
)];
static STUDIO_PLUGINS: &[Rule] = &[rule(
    Prefix(STUDIO),
    Expect::Dir,
    Cat::Extensions,
    Protected,
    RiskLevel::High,
    High,
    Docs,
    "Android Studio plugins for this version.",
    Some(DIRS_DOC),
)];
static STUDIO_SYSTEM: &[Rule] = &[rule(
    Prefix(STUDIO),
    Expect::Dir,
    Cat::Cache,
    ReviewRequired,
    RiskLevel::Medium,
    High,
    Docs,
    "Android Studio's system (cache) folder for this version, including logs on Linux. The documentation does not say it is safe to delete; not offered.",
    Some(DIRS_DOC),
)];
static STUDIO_LOGS: &[Rule] = &[rule(
    Prefix(STUDIO),
    Expect::Dir,
    Cat::Logs,
    ReviewRequired,
    RiskLevel::Medium,
    High,
    Docs,
    "Android Studio logs for this version. Deletion is not documented; not offered.",
    Some(DIRS_DOC),
)];

pub struct Android;

impl Detector for Android {
    fn manifest(&self) -> &'static DetectorManifest {
        &MANIFEST
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let h = Some(home.as_path());
        let mut c = Collector::default();
        let mut notes = Vec::new();

        let user_home = ctx
            .env
            .path_var("ANDROID_USER_HOME")
            .unwrap_or_else(|| home.join(".android"));
        c.root(&RootSpec {
            label: "Android user home (~/.android)",
            path: user_home.clone(),
            rules: USER_HOME_RULES,
            unmatched: "Android SDK tool preferences; not classified further. Inspection only.",
            home: h,
            report_unmatched: true,
        });
        if let Some(avd) = ctx
            .env
            .path_var("ANDROID_AVD_HOME")
            .filter(|p| *p != user_home.join("avd"))
        {
            c.root(&RootSpec {
                label: "Virtual devices (ANDROID_AVD_HOME)",
                path: avd,
                rules: AVD_RULES,
                unmatched: "Not described in Android's documentation; inspection only.",
                home: h,
                report_unmatched: true,
            });
        }

        let sdk = match (ctx.env.path_var("ANDROID_HOME"), ctx.env.os, &ctx.dirs.data) {
            (Some(p), _, _) => Some(p),
            (None, TargetOs::Windows, Some(local)) => Some(local.join("Android").join("Sdk")),
            _ => {
                notes.push("ANDROID_HOME is not set; the SDK location on this platform is not documented, so the SDK was not inspected.".to_owned());
                None
            }
        };
        if let Some(sdk) = sdk {
            c.root(&RootSpec {
                label: "Android SDK",
                path: sdk,
                rules: SDK_RULES,
                unmatched: "",
                home: h,
                report_unmatched: true,
            });
        }

        // Android Studio folders sit next to other Google products; only AndroidStudio* children are reported.
        let google = |p: &std::path::Path| p.join("Google");
        let mut studio = |label, path: Option<std::path::PathBuf>, rules: &'static [Rule]| {
            if let Some(path) = path {
                c.root(&RootSpec {
                    label,
                    path,
                    rules,
                    unmatched: "",
                    home: h,
                    report_unmatched: false,
                });
            }
        };
        match ctx.env.os {
            TargetOs::Linux => {
                studio(
                    "Android Studio settings",
                    ctx.dirs.config.as_deref().map(google),
                    STUDIO_CONFIG,
                );
                studio(
                    "Android Studio plugins",
                    ctx.dirs.data.as_deref().map(google),
                    STUDIO_PLUGINS,
                );
                studio(
                    "Android Studio system (cache)",
                    ctx.dirs.cache.as_deref().map(google),
                    STUDIO_SYSTEM,
                );
            }
            TargetOs::MacOs => {
                studio(
                    "Android Studio settings",
                    ctx.dirs.config.as_deref().map(google),
                    STUDIO_CONFIG,
                );
                studio(
                    "Android Studio system (cache)",
                    ctx.dirs.cache.as_deref().map(google),
                    STUDIO_SYSTEM,
                );
                studio(
                    "Android Studio logs",
                    Some(home.join("Library").join("Logs").join("Google")),
                    STUDIO_LOGS,
                );
            }
            TargetOs::Windows => {
                studio(
                    "Android Studio settings",
                    ctx.dirs.config.as_deref().map(google),
                    STUDIO_CONFIG,
                );
                studio(
                    "Android Studio system (cache)",
                    ctx.dirs.data.as_deref().map(google),
                    STUDIO_SYSTEM,
                );
            }
        }

        let versions: Vec<String> = ctx
            .dirs
            .config
            .as_deref()
            .map(|c| child_names(&c.join("Google")))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|n| {
                n.strip_prefix(STUDIO)
                    .map(|v| v.trim_start_matches("Preview").to_owned())
            })
            .filter(|v| !v.is_empty())
            .collect();
        c.finish(&MANIFEST, Confidence::High, versions, notes)
    }
}
