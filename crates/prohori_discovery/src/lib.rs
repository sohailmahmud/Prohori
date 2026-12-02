//! Application discovery.
//!
//! A detector locates a tool's data directories and classifies what it finds,
//! using only directory listings and `lstat` metadata. Detectors never read
//! file contents, never follow symlinks and never mutate anything; a test in
//! this crate fails if mutating filesystem APIs appear in its source.
//!
//! Detector output is *advisory*: `prohori_classifier` applies global safety
//! guards afterwards, and only the classifier's result is authoritative.

mod contract;
pub mod detectors;
mod rules;

pub use contract::{
    DetectContext, DetectedApplication, Detector, DetectorManifest, LocationReport, LocationStatus,
};

/// Run detection, the classifier's guards and the user-rule overlay: the
/// authoritative classification for every resource of one run.
pub fn discover_classified(
    ctx: &DetectContext,
    policy: &prohori_classifier::Policy,
) -> Vec<DetectedApplication> {
    let mut apps = discover(ctx);
    for a in &mut apps {
        for r in &mut a.resources {
            *r = prohori_classifier::enforce(std::mem::replace(r, placeholder()), policy);
        }
    }
    prohori_classifier::apply_user_rules(
        apps.iter_mut().flat_map(|a| a.resources.iter_mut()),
        &ctx.user_rules,
    );
    apps
}

fn placeholder() -> prohori_core::Resource {
    prohori_core::Resource {
        path: std::path::PathBuf::new(),
        kind: prohori_core::EntryKind::Other,
        category: prohori_core::ResourceCategory::Unrecognized,
        classification: prohori_core::Classification::Protected,
        risk: prohori_core::RiskLevel::Critical,
        confidence: prohori_core::Confidence::Low,
        evidence: prohori_core::Evidence {
            kind: prohori_core::EvidenceKind::ProhoriPolicy,
            summary: String::new(),
            source_url: None,
        },
        policy_notes: Vec::new(),
    }
}
pub use rules::{Expect, NameMatch, RootSpec, Rule};

/// All trusted, built-in detectors. Dynamic third-party plugins are out of scope.
pub fn builtin_detectors() -> Vec<Box<dyn Detector>> {
    vec![
        Box::new(detectors::claude_code::ClaudeCode),
        Box::new(detectors::codex::Codex),
        Box::new(detectors::cursor::Cursor),
        Box::new(detectors::node::Npm),
        Box::new(detectors::node::Pnpm),
        Box::new(detectors::node::Yarn),
        Box::new(detectors::dart::DartPubCache),
        Box::new(detectors::gradle::Gradle),
        Box::new(detectors::android::Android),
        Box::new(detectors::ollama::Ollama),
        Box::new(detectors::lmstudio::LmStudio),
        Box::new(detectors::user_rules::UserReviewRules),
    ]
}

/// Run every built-in detector that supports the context's OS.
pub fn discover(ctx: &DetectContext) -> Vec<DetectedApplication> {
    builtin_detectors()
        .iter()
        .filter(|d| d.manifest().platforms.contains(&ctx.env.os))
        .filter_map(|d| d.detect(ctx))
        .collect()
}

#[cfg(test)]
mod read_only_guard {
    const SOURCES: &[(&str, &str)] = &[
        ("lib.rs", include_str!("lib.rs")),
        ("contract.rs", include_str!("contract.rs")),
        ("rules.rs", include_str!("rules.rs")),
        ("claude_code.rs", include_str!("detectors/claude_code.rs")),
        ("codex.rs", include_str!("detectors/codex.rs")),
        ("cursor.rs", include_str!("detectors/cursor.rs")),
        ("mod.rs", include_str!("detectors/mod.rs")),
        ("node.rs", include_str!("detectors/node.rs")),
        ("dart.rs", include_str!("detectors/dart.rs")),
        ("gradle.rs", include_str!("detectors/gradle.rs")),
        ("android.rs", include_str!("detectors/android.rs")),
        ("ollama.rs", include_str!("detectors/ollama.rs")),
        ("lmstudio.rs", include_str!("detectors/lmstudio.rs")),
        ("user_rules.rs", include_str!("detectors/user_rules.rs")),
    ];
    const FORBIDDEN: &[&str] = &[
        "remove_file",
        "remove_dir",
        "fs::rename",
        "fs::write",
        "fs::copy",
        "File::create",
        "File::open",
        "OpenOptions",
        "read_to_string",
        "fs::read(",
        "set_permissions",
        "hard_link",
        "create_dir",
        "Command::new",
        "process::Command",
    ];

    #[test]
    fn detectors_are_side_effect_free_and_never_read_contents() {
        for (name, src) in SOURCES {
            let code = src.split("#[cfg(test)]").next().unwrap_or(src);
            for f in FORBIDDEN {
                assert!(!code.contains(f), "{name} contains forbidden API `{f}`");
            }
        }
    }
}
