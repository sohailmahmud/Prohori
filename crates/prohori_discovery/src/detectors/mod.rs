//! Built-in detectors. Each file documents its evidence sources; paths and
//! classifications must not be added without a cited source
//! (docs/product/DETECTORS.md, ADR-0006).

pub mod android;
pub mod claude_code;
pub mod codex;
pub mod cursor;
pub mod dart;
pub mod gradle;
pub mod lmstudio;
pub mod node;
pub mod ollama;
pub mod user_rules;

use prohori_core::{Confidence, Resource};

use crate::rules::{RootSpec, inspect_root};
use crate::{DetectedApplication, DetectorManifest, LocationReport};

/// Accumulates inspected locations for one detector.
#[derive(Default)]
pub(crate) struct Collector {
    pub locations: Vec<LocationReport>,
    pub resources: Vec<Resource>,
}

impl Collector {
    pub fn root(&mut self, spec: &RootSpec<'_>) {
        let (loc, res) = inspect_root(spec);
        self.locations.push(loc);
        self.resources.extend(res);
    }

    /// `None` when nothing was found at any location.
    pub fn finish(
        self,
        m: &'static DetectorManifest,
        confidence: Confidence,
        app_versions: Vec<String>,
        notes: Vec<String>,
    ) -> Option<DetectedApplication> {
        if self.resources.is_empty() {
            return None;
        }
        Some(DetectedApplication {
            detector_id: m.id,
            display_name: m.display_name,
            detector_version: m.version,
            confidence,
            app_versions,
            locations: self.locations,
            resources: self.resources,
            notes,
        })
    }
}
