//! Functions and types exported to Dart.
//!
//! The types here are bridge DTOs, deliberately separate from `prohori_core`
//! so the core contracts carry no bridge-specific annotations. Byte counts are
//! `i64` because they map to a native Dart `int`.

use flutter_rust_bridge::frb;

use crate::engine;
use crate::frb_generated::StreamSink;

#[derive(Clone, Debug)]
pub struct EngineInfo {
    pub engine_version: String,
    pub schema_version: i64,
    pub database_path: String,
    /// Scans found still "running" from a previous session and marked interrupted.
    pub interrupted_scans_recovered: u32,
    /// Discovery runs found still "running" and marked interrupted.
    pub interrupted_discoveries_recovered: u32,
    /// Cleanup items whose interrupted state was reconciled against the filesystem at start.
    pub cleanup_items_reconciled: u32,
    /// Quarantine folder, or `None` if quarantine is unavailable on this platform.
    pub quarantine_path: Option<String>,
    /// Whether this platform reports allocated (on-disk) size.
    pub allocated_size_supported: bool,
}

#[derive(Clone, Debug)]
pub struct ScanRequest {
    pub root_path: String,
    /// `None` uses the engine default.
    pub concurrency: Option<u32>,
    pub stay_on_filesystem: bool,
    pub top_files: u32,
    pub top_dirs: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanEventKind {
    Started,
    Progress,
    Completed,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanStatusDto {
    Running,
    Completed,
    Cancelled,
    Failed,
    Interrupted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKindDto {
    File,
    Directory,
    Symlink,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueKindDto {
    PermissionDenied,
    Vanished,
    MountBoundarySkipped,
    ReparsePointSkipped,
    Io,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanProgressDto {
    pub files: i64,
    pub directories: i64,
    pub logical_bytes: i64,
    pub issues: i64,
    pub current_path: Option<String>,
    pub elapsed_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanTotalsDto {
    pub files: i64,
    pub directories: i64,
    pub symlinks: i64,
    pub other_entries: i64,
    pub logical_bytes: i64,
    pub allocated_bytes: Option<i64>,
    pub hardlink_duplicates: i64,
    pub issues: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntrySummaryDto {
    pub path: String,
    pub kind: EntryKindDto,
    pub logical_bytes: i64,
    pub allocated_bytes: Option<i64>,
    pub file_count: i64,
    pub complete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanIssueDto {
    pub kind: IssueKindDto,
    pub path: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanReportDto {
    pub session_id: i64,
    pub root: String,
    pub status: ScanStatusDto,
    pub started_at_ms: i64,
    pub duration_ms: i64,
    pub totals: ScanTotalsDto,
    pub root_children: Vec<EntrySummaryDto>,
    pub top_files: Vec<EntrySummaryDto>,
    pub top_dirs: Vec<EntrySummaryDto>,
    pub issues: Vec<ScanIssueDto>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanSessionDto {
    pub id: i64,
    pub root_path: String,
    pub status: ScanStatusDto,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
    pub duration_ms: Option<i64>,
    pub totals: ScanTotalsDto,
    pub error_message: Option<String>,
}

/// One event on a scan's stream. Exactly one of the optional payloads is set,
/// according to `kind` (`Started` carries none).
#[derive(Clone, Debug)]
pub struct ScanEvent {
    pub kind: ScanEventKind,
    pub session_id: i64,
    pub progress: Option<ScanProgressDto>,
    pub report: Option<ScanReportDto>,
    pub error: Option<String>,
    /// Set on `Completed` if the report could not be saved to history.
    pub persistence_warning: Option<String>,
}

#[frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// Default worker count chosen by the engine for this machine.
#[frb(sync)]
pub fn default_scan_concurrency() -> u32 {
    engine::default_concurrency()
}

/// Open the metadata database in `data_dir` (created if missing), apply
/// migrations and reconcile scans interrupted by a previous shutdown.
pub fn init_engine(data_dir: String) -> anyhow::Result<EngineInfo> {
    engine::init(&data_dir)
}

/// Validate the root and start a read-only scan on a background thread.
///
/// Root validation errors are returned immediately. Afterwards events arrive on
/// `sink`: `Started`, any number of `Progress`, then `Completed` or `Failed`.
/// If the Dart side stops listening, the scan is cancelled.
pub fn start_scan(request: ScanRequest, sink: StreamSink<ScanEvent>) -> anyhow::Result<()> {
    let engine = engine::get()?;
    let prepared = engine.prepare_scan(&request)?;
    std::thread::Builder::new()
        .name(format!("prohori-scan-{}", prepared.session_id))
        .spawn(move || {
            engine.run_prepared(prepared, |event| sink.add(event).is_ok());
        })?;
    Ok(())
}

/// Request cancellation. Returns `false` if no such scan is running.
#[frb(sync)]
pub fn cancel_scan(session_id: i64) -> bool {
    engine::get().is_ok_and(|e| e.cancel(session_id))
}

/// Most recent scan sessions, newest first.
pub fn list_scans(limit: u32) -> anyhow::Result<Vec<ScanSessionDto>> {
    engine::get()?.list_scans(limit)
}

/// Load a stored report.
pub fn load_scan(session_id: i64) -> anyhow::Result<ScanReportDto> {
    engine::get()?.load_scan(session_id)
}
