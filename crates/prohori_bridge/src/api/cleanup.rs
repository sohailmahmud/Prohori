//! Cleanup preview/approval/execution and quarantine, exported to Dart.

use flutter_rust_bridge::frb;

use crate::api::discovery::{ClassificationDto, ResourceCategoryDto, RiskLevelDto};
use crate::api::scan::EntryKindDto;
use crate::engine;
use crate::frb_generated::StreamSink;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupCandidateDto {
    /// Identifier within this preview.
    pub id: u32,
    pub app_name: String,
    pub detector_id: String,
    pub path: String,
    pub kind: EntryKindDto,
    pub classification: ClassificationDto,
    pub category: ResourceCategoryDto,
    pub risk: RiskLevelDto,
    pub evidence_summary: String,
    pub source_url: Option<String>,
    pub policy_notes: Vec<String>,
    /// `None` when the item could not be measured.
    pub logical_bytes: Option<i64>,
    pub file_count: Option<i64>,
    /// User-facing reasons this item cannot be approved. Empty when approvable.
    pub blockers: Vec<String>,
    pub requires_acknowledgement: bool,
    pub selected_by_default: bool,
    pub method: String,
    pub recovery: String,
    pub consequences: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupPreviewDto {
    pub preview_id: i64,
    pub created_at_ms: i64,
    pub expires_at_ms: i64,
    pub candidates: Vec<CleanupCandidateDto>,
    pub not_offered_protected: u32,
    pub not_offered_unknown: u32,
    pub not_offered_high_risk_review: u32,
    pub quarantine_available: bool,
    pub quarantine_path: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CleanupApprovalDto {
    pub preview_id: i64,
    pub item_ids: Vec<u32>,
    /// Review-required items the user explicitly acknowledged.
    pub acknowledged_ids: Vec<u32>,
    pub understands_quarantine_is_not_backup: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupItemStateDto {
    Pending,
    Validating,
    Executing,
    Verifying,
    Quarantined,
    Skipped,
    Failed,
    RecoveryRequired,
    Restoring,
    Restored,
    Purging,
    Purged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupOperationStateDto {
    Pending,
    Validating,
    Executing,
    Verifying,
    Completed,
    Failed,
    PartiallyCompleted,
    Cancelled,
    RecoveryRequired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupEventKind {
    Started,
    ItemFinished,
    Completed,
}

#[derive(Clone, Debug)]
pub struct CleanupEvent {
    pub kind: CleanupEventKind,
    pub operation_id: i64,
    /// Preview candidate id (ItemFinished).
    pub candidate_id: Option<u32>,
    pub item_state: Option<CleanupItemStateDto>,
    pub detail: Option<String>,
    /// Completed only.
    pub operation_state: Option<CleanupOperationStateDto>,
    pub quarantined_count: u32,
    pub quarantined_bytes: i64,
    pub not_moved_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuarantineItemDto {
    pub id: i64,
    pub operation_id: i64,
    pub original_path: String,
    pub app_name: String,
    pub classification: ClassificationDto,
    pub kind: EntryKindDto,
    pub logical_bytes: i64,
    pub file_count: i64,
    pub state: CleanupItemStateDto,
    pub detail: Option<String>,
    pub quarantined_at_ms: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreConflictPolicyDto {
    /// Leave the item in quarantine if the original location is occupied.
    Skip,
    /// Restore next to the original under a new name.
    RestoreAlongside,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemOutcomeDto {
    pub item_id: i64,
    pub success: bool,
    pub state: CleanupItemStateDto,
    pub message: String,
    pub path: Option<String>,
}

/// Build a fresh, read-only cleanup preview from live detection.
pub fn prepare_cleanup_preview() -> anyhow::Result<CleanupPreviewDto> {
    engine::get()?.prepare_cleanup_preview(None)
}

/// Validate the approval and start moving approved items to quarantine.
/// Approval errors are returned immediately; nothing is moved in that case.
pub fn execute_cleanup(
    approval: CleanupApprovalDto,
    sink: StreamSink<CleanupEvent>,
) -> anyhow::Result<()> {
    let engine = engine::get()?;
    let job = engine.approve_cleanup(&approval)?;
    std::thread::Builder::new()
        .name("prohori-cleanup".into())
        .spawn(move || engine.run_cleanup(job, |e| sink.add(e).is_ok()))?;
    Ok(())
}

/// Stop after the current item. Never interrupts a move in progress.
#[frb(sync)]
pub fn cancel_cleanup(operation_id: i64) -> bool {
    engine::get().is_ok_and(|e| e.cancel_cleanup(operation_id))
}

/// Items currently in quarantine (including ones needing manual recovery).
pub fn list_quarantine() -> anyhow::Result<Vec<QuarantineItemDto>> {
    engine::get()?.list_quarantine()
}

pub fn restore_quarantined(
    item_ids: Vec<i64>,
    on_conflict: RestoreConflictPolicyDto,
) -> anyhow::Result<Vec<ItemOutcomeDto>> {
    engine::get()?.restore_quarantined(&item_ids, on_conflict)
}

/// Permanently delete quarantined items. `confirmation` must be exactly `DELETE`.
pub fn purge_quarantined(
    item_ids: Vec<i64>,
    confirmation: String,
) -> anyhow::Result<Vec<ItemOutcomeDto>> {
    engine::get()?.purge_quarantined(&item_ids, &confirmation)
}
