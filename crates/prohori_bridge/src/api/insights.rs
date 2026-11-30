//! Storage history and reports.

use crate::api::discovery::ClassificationTotalsDto;
use crate::engine;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppTotalDto {
    pub name: String,
    pub bytes: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryPointDto {
    pub run_id: i64,
    pub started_at_ms: i64,
    pub totals: ClassificationTotalsDto,
    pub per_app: Vec<AppTotalDto>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootPointDto {
    pub session_id: i64,
    pub started_at_ms: i64,
    pub logical_bytes: i64,
    pub files: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootSeriesDto {
    pub root: String,
    pub points: Vec<RootPointDto>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageHistoryDto {
    /// Completed detection runs, oldest first.
    pub detections: Vec<HistoryPointDto>,
    /// Completed folder scans per folder, oldest first.
    pub folders: Vec<RootSeriesDto>,
}

/// Measured history only; empty lists when there is none.
pub fn storage_history(limit: u32) -> anyhow::Result<StorageHistoryDto> {
    engine::get()?.storage_history(limit)
}

/// A Markdown report. `redact` removes every path and folder name.
pub fn build_report(redact: bool) -> anyhow::Result<String> {
    engine::get()?.build_report(redact, None)
}
