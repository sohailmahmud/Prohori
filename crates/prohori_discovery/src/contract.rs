use std::path::PathBuf;

use prohori_core::{Confidence, Resource, UserRule};
use prohori_platform::{Environment, KnownDirs, TargetOs};

/// Inputs to detection. Built from the real process environment in the app and
/// from a synthetic environment (fake home in a temp dir) in tests.
#[derive(Clone, Debug)]
pub struct DetectContext {
    pub env: Environment,
    pub dirs: KnownDirs,
    /// The user's rules (loaded by the engine from its database).
    pub user_rules: Vec<UserRule>,
}

impl DetectContext {
    pub fn new(env: Environment) -> Self {
        let dirs = KnownDirs::resolve(&env);
        Self {
            env,
            dirs,
            user_rules: Vec::new(),
        }
    }

    pub fn with_user_rules(mut self, rules: Vec<UserRule>) -> Self {
        self.user_rules = rules;
        self
    }

    pub fn current() -> Option<Self> {
        Environment::current().map(Self::new)
    }
}

/// Static, versioned description of a detector.
#[derive(Debug)]
pub struct DetectorManifest {
    /// Stable identifier; never reused for a different tool.
    pub id: &'static str,
    pub display_name: &'static str,
    /// Bumped whenever paths or classifications change.
    pub version: &'static str,
    pub platforms: &'static [TargetOs],
    /// Date the evidence sources were last reviewed (YYYY-MM-DD).
    pub evidence_reviewed_on: &'static str,
    pub sources: &'static [&'static str],
    /// Executable names whose running processes block cleanup of this tool's data.
    pub process_names: &'static [&'static str],
}

pub trait Detector: Send + Sync {
    fn manifest(&self) -> &'static DetectorManifest;

    /// Inspect the machine. Must be deterministic and side-effect-free.
    /// Returns `None` when none of the tool's locations exist.
    fn detect(&self, ctx: &DetectContext) -> Option<DetectedApplication>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocationStatus {
    Present,
    Missing,
    /// Exists but is a symlink, a file where a directory was expected, etc.
    NotInspected(String),
    Inaccessible(String),
}

/// A location the detector checked, whether or not it existed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocationReport {
    pub label: String,
    pub path: PathBuf,
    pub status: LocationStatus,
}

#[derive(Clone, Debug)]
pub struct DetectedApplication {
    pub detector_id: &'static str,
    pub display_name: &'static str,
    pub detector_version: &'static str,
    /// How sure we are that these locations belong to this tool.
    pub confidence: Confidence,
    /// Installed versions where determinable without reading file contents.
    pub app_versions: Vec<String>,
    pub locations: Vec<LocationReport>,
    pub resources: Vec<Resource>,
    pub notes: Vec<String>,
}
