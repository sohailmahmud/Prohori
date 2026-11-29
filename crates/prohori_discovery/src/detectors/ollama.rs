//! Ollama local models.
//!
//! Evidence reviewed 2026-11-29: <https://docs.ollama.com/faq> ("Where are models stored?":
//! macOS `~/.ollama/models`, Linux `/usr/share/ollama/.ollama/models`, Windows
//! `C:\Users\%username%\.ollama\models`; `OLLAMA_MODELS` changes it; the key pair
//! `id_ed25519.pub` lives in the same `.ollama` folder).
//!
//! Local models are never offered for cleanup (product brief: models need a separate,
//! user-controlled flow). Models are inventory only.

use prohori_core::{
    Classification::Protected,
    Confidence::{self, High},
    EvidenceKind::OfficialDocumentation as Docs,
    ResourceCategory as Cat, RiskLevel,
};
use prohori_platform::TargetOs;

use super::Collector;
use crate::rules::{
    Expect,
    NameMatch::{Any, Exact},
    RootSpec, Rule, rule,
};
use crate::{DetectContext, DetectedApplication, Detector, DetectorManifest};

const FAQ: &str = "https://docs.ollama.com/faq";

static MANIFEST: DetectorManifest = DetectorManifest {
    id: "ollama",
    display_name: "Ollama",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[FAQ],
    process_names: &["ollama"],
};

static DOT_OLLAMA: &[Rule] = &[rule(
    Exact("models"),
    Expect::Dir,
    Cat::AiModels,
    Protected,
    RiskLevel::High,
    High,
    Docs,
    "Downloaded models. Remove models with Ollama itself; Prohori never offers local models for cleanup.",
    Some(FAQ),
)];
static MODELS: &[Rule] = &[rule(
    Any,
    Expect::Any,
    Cat::AiModels,
    Protected,
    RiskLevel::High,
    High,
    Docs,
    "Part of Ollama's model store (OLLAMA_MODELS). Remove models with Ollama itself.",
    Some(FAQ),
)];

pub struct Ollama;

impl Detector for Ollama {
    fn manifest(&self) -> &'static DetectorManifest {
        &MANIFEST
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let h = Some(home.as_path());
        let mut c = Collector::default();
        let unmatched = "Not described in Ollama's documentation; inspection only.";
        c.root(&RootSpec {
            label: "~/.ollama",
            path: home.join(".ollama"),
            rules: DOT_OLLAMA,
            unmatched,
            home: h,
            report_unmatched: true,
        });
        if ctx.env.os == TargetOs::Linux {
            c.root(&RootSpec {
                label: "System service data (/usr/share/ollama/.ollama)",
                path: "/usr/share/ollama/.ollama".into(),
                rules: DOT_OLLAMA,
                unmatched,
                home: h,
                report_unmatched: true,
            });
        }
        if let Some(models) = ctx.env.path_var("OLLAMA_MODELS") {
            c.root(&RootSpec {
                label: "OLLAMA_MODELS",
                path: models,
                rules: MODELS,
                unmatched,
                home: h,
                report_unmatched: true,
            });
        }
        c.finish(
            &MANIFEST,
            Confidence::High,
            vec![],
            vec!["Local models are inventory only; Prohori never offers them for cleanup.".into()],
        )
    }
}
