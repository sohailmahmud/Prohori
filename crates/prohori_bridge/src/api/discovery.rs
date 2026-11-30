//! Application discovery, exported to Dart.

use flutter_rust_bridge::frb;

use crate::api::scan::{EntryKindDto, ScanStatusDto};
use crate::engine;
use crate::frb_generated::StreamSink;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassificationDto {
    Protected,
    Unknown,
    ReviewRequired,
    VerifiedDisposable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskLevelDto {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfidenceDto {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceCategoryDto {
    Credentials,
    Configuration,
    AiSessions,
    UserContent,
    Extensions,
    AiModels,
    Installation,
    Logs,
    Cache,
    ApplicationState,
    UserSelected,
    Unrecognized,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceKindDto {
    OfficialDocumentation,
    CommunityReport,
    ProhoriPolicy,
    UserRule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocationStatusDto {
    Present,
    Missing,
    NotInspected,
    Inaccessible,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceDto {
    pub path: String,
    pub kind: EntryKindDto,
    pub category: ResourceCategoryDto,
    pub classification: ClassificationDto,
    pub risk: RiskLevelDto,
    pub confidence: ConfidenceDto,
    pub evidence_kind: EvidenceKindDto,
    pub evidence_summary: String,
    pub source_url: Option<String>,
    /// Explanations added when Prohori's safety policy overrode the detector.
    pub policy_notes: Vec<String>,
    pub logical_bytes: i64,
    pub allocated_bytes: Option<i64>,
    pub file_count: i64,
    pub measured_complete: bool,
    /// Computed by the engine; only verified-disposable resources are eligible.
    pub cleanup_eligible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocationDto {
    pub label: String,
    pub path: String,
    pub status: LocationStatusDto,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassificationTotalsDto {
    pub protected: i64,
    pub unknown: i64,
    pub review_required: i64,
    pub verified_disposable: i64,
    pub total: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredAppDto {
    pub detector_id: String,
    pub display_name: String,
    pub detector_version: String,
    pub confidence: ConfidenceDto,
    pub app_versions: Vec<String>,
    pub locations: Vec<LocationDto>,
    pub resources: Vec<ResourceDto>,
    pub notes: Vec<String>,
    pub totals: ClassificationTotalsDto,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryReportDto {
    pub run_id: i64,
    pub status: ScanStatusDto,
    pub os: String,
    pub started_at_ms: i64,
    pub duration_ms: i64,
    pub apps: Vec<DiscoveredAppDto>,
    pub totals: ClassificationTotalsDto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscoveryEventKind {
    Started,
    Progress,
    Completed,
    Failed,
}

#[derive(Clone, Debug)]
pub struct DiscoveryEvent {
    pub kind: DiscoveryEventKind,
    pub run_id: i64,
    /// Resources measured so far / to measure (Progress).
    pub done: u32,
    pub total: u32,
    pub current_path: Option<String>,
    pub report: Option<DiscoveryReportDto>,
    pub error: Option<String>,
    pub persistence_warning: Option<String>,
}

/// Detect supported tools in the current user's standard locations, classify
/// and measure what they store. Read-only. Events: `Started`, `Progress`*,
/// then `Completed` or `Failed`.
pub fn start_discovery(sink: StreamSink<DiscoveryEvent>) -> anyhow::Result<()> {
    let engine = engine::get()?;
    let prepared = engine.prepare_discovery(None)?;
    std::thread::Builder::new()
        .name(format!("prohori-discovery-{}", prepared.run_id))
        .spawn(move || engine.run_discovery(prepared, |e| sink.add(e).is_ok()))?;
    Ok(())
}

#[frb(sync)]
pub fn cancel_discovery(run_id: i64) -> bool {
    engine::get().is_ok_and(|e| e.cancel_discovery(run_id))
}

/// The most recent completed discovery, if any.
pub fn latest_discovery() -> anyhow::Result<Option<DiscoveryReportDto>> {
    engine::get()?.latest_discovery()
}
