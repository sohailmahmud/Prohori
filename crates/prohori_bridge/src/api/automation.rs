//! Scheduled read-only scans (ADR-0015). Nothing scheduled can change files.

use crate::engine;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleDto {
    /// 0 = off. Allowed: 0, 6, 24, 168.
    pub detection_interval_hours: u32,
    /// Folders re-scanned (read-only) with each scheduled run.
    pub scan_roots: Vec<String>,
    pub last_run_ms: Option<i64>,
    /// `None` while off, or when it has never run (then it runs at the next check, within a minute).
    pub next_run_ms: Option<i64>,
    pub allowed_intervals_hours: Vec<u32>,
}

pub fn get_schedule() -> anyhow::Result<ScheduleDto> {
    engine::get()?.schedule()
}

pub fn set_schedule(
    detection_interval_hours: u32,
    scan_roots: Vec<String>,
) -> anyhow::Result<ScheduleDto> {
    engine::get()?.set_schedule(detection_interval_hours, scan_roots)
}
