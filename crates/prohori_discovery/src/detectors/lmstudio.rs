//! LM Studio local models.
//!
//! Evidence reviewed 2026-11-29: LM Studio's documentation
//! (<https://lmstudio.ai/docs/app/basics/download-model>, "Changing the models directory")
//! says the models folder can be changed in My Models, but **does not document a default
//! location**. `~/.lmstudio` and the older `~/.cache/lm-studio` are inspected as commonly used
//! locations, with low confidence. Models are protected (never offered); everything else is Unknown.

use prohori_core::{
    Classification::Protected,
    Confidence::{self, Low},
    EvidenceKind::ProhoriPolicy,
    ResourceCategory as Cat, RiskLevel,
};
use prohori_platform::TargetOs;

use super::Collector;
use crate::rules::{Expect, NameMatch::Exact, RootSpec, Rule, rule};
use crate::{DetectContext, DetectedApplication, Detector, DetectorManifest};

const DOC: &str = "https://lmstudio.ai/docs/app/basics/download-model";

static MANIFEST: DetectorManifest = DetectorManifest {
    id: "lmstudio",
    display_name: "LM Studio",
    version: "1.0.0",
    platforms: &[TargetOs::Linux, TargetOs::MacOs, TargetOs::Windows],
    evidence_reviewed_on: "2026-11-29",
    sources: &[DOC],
    process_names: &["lm studio", "lm-studio", "lmstudio", "lms"],
};

static RULES: &[Rule] = &[rule(
    Exact("models"),
    Expect::Dir,
    Cat::AiModels,
    Protected,
    RiskLevel::High,
    Low,
    ProhoriPolicy,
    "Downloaded models. Manage them in LM Studio's My Models; Prohori never offers local models for cleanup.",
    Some(DOC),
)];

pub struct LmStudio;

impl Detector for LmStudio {
    fn manifest(&self) -> &'static DetectorManifest {
        &MANIFEST
    }

    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication> {
        let home = ctx.dirs.home.as_ref()?;
        let h = Some(home.as_path());
        let unmatched = "LM Studio does not document this folder's contents; inspection only.";
        let mut c = Collector::default();
        c.root(&RootSpec {
            label: "~/.lmstudio",
            path: home.join(".lmstudio"),
            rules: RULES,
            unmatched,
            home: h,
            report_unmatched: true,
        });
        if let Some(cache) = &ctx.dirs.cache {
            c.root(&RootSpec {
                label: "Older location (cache/lm-studio)",
                path: cache.join("lm-studio"),
                rules: RULES,
                unmatched,
                home: h,
                report_unmatched: true,
            });
        }
        c.finish(
            &MANIFEST,
            Confidence::Low,
            vec![],
            vec![
                "LM Studio does not document its default folders; these are commonly used locations.".into(),
                "A models folder changed in My Models is not detected.".into(),
            ],
        )
    }
}
