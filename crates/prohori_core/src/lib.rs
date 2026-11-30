//! Shared contracts for the Prohori engine.
//!
//! This crate has no filesystem side effects. It defines the vocabulary every
//! other crate speaks: scan requests and options, progress snapshots, reports,
//! issues, errors and the cooperative cancellation token.

mod cancel;
mod classification;
mod discovery;
mod error;
mod scan;
mod user_rules;

pub use cancel::CancelToken;
pub use classification::{
    Classification, Confidence, Evidence, EvidenceKind, Resource, ResourceCategory, RiskLevel,
};
pub use discovery::{
    ClassificationTotals, DiscoveredApp, DiscoveredLocation, DiscoveryReport, MeasuredResource,
};
pub use error::{ProhoriError, Result};
pub use scan::{
    EntryKind, EntrySummary, IssueKind, ScanIssue, ScanOptions, ScanProgress, ScanReport,
    ScanStatus, ScanTotals,
};
pub use user_rules::{UserRule, UserRuleKind};

/// Version of the engine, recorded with every scan session.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Milliseconds since the Unix epoch (UTC). Returns 0 if the clock is before the epoch.
pub fn now_utc_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}
