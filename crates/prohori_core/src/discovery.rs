//! Measured, classified discovery results (what is persisted and shown).

use crate::{Classification, Confidence, Resource, ScanStatus};

/// A classified resource plus its measured size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasuredResource {
    pub resource: Resource,
    pub logical_bytes: u64,
    pub allocated_bytes: Option<u64>,
    pub file_count: u64,
    /// `false` if measurement was partial (permission errors, cancellation).
    pub measured_complete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredLocation {
    pub label: String,
    pub path: String,
    /// `present`, `missing`, `not_inspected`, `inaccessible`.
    pub status: String,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredApp {
    pub detector_id: String,
    pub display_name: String,
    pub detector_version: String,
    pub confidence: Confidence,
    pub app_versions: Vec<String>,
    pub locations: Vec<DiscoveredLocation>,
    pub resources: Vec<MeasuredResource>,
    pub notes: Vec<String>,
}

/// Bytes per classification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClassificationTotals {
    pub protected: u64,
    pub unknown: u64,
    pub review_required: u64,
    pub verified_disposable: u64,
}

impl ClassificationTotals {
    pub fn add(&mut self, c: Classification, bytes: u64) {
        let slot = match c {
            Classification::Protected => &mut self.protected,
            Classification::Unknown => &mut self.unknown,
            Classification::ReviewRequired => &mut self.review_required,
            Classification::VerifiedDisposable => &mut self.verified_disposable,
        };
        *slot = slot.saturating_add(bytes);
    }

    pub fn total(&self) -> u64 {
        self.protected
            .saturating_add(self.unknown)
            .saturating_add(self.review_required)
            .saturating_add(self.verified_disposable)
    }

    pub fn of_apps(apps: &[DiscoveredApp]) -> Self {
        let mut t = Self::default();
        for a in apps {
            for r in &a.resources {
                t.add(r.resource.classification, r.logical_bytes);
            }
        }
        t
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryReport {
    pub status: ScanStatus,
    pub os: String,
    pub apps: Vec<DiscoveredApp>,
    pub duration_ms: u64,
}
