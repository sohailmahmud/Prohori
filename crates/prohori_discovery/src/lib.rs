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
pub use rules::{Expect, NameMatch, RootSpec, Rule};

/// All trusted, built-in detectors. Dynamic third-party plugins are out of scope.
pub fn builtin_detectors() -> Vec<Box<dyn Detector>> {
    vec![
        Box::new(detectors::claude_code::ClaudeCode),
        Box::new(detectors::codex::Codex),
        Box::new(detectors::cursor::Cursor),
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
            let code = src.split("mod read_only_guard").next().unwrap_or(src);
            for f in FORBIDDEN {
                assert!(!code.contains(f), "{name} contains forbidden API `{f}`");
            }
        }
    }
}
