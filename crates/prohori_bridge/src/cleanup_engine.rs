//! Cleanup execution, quarantine management and restart reconciliation.
//!
//! Order of operations for every approved item (CLEANUP_SAFETY.md):
//! journal `validating` → revalidate → journal `executing` + slot → move →
//! journal `verifying` → verify on disk → journal `quarantined`.
//! At startup, any item left mid-way is reconciled against the filesystem.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, bail};
use prohori_classifier::Policy;
use prohori_cleanup::{validate_approval, Approval, Candidate, Planner, Preview, PREVIEW_TTL};
use prohori_core::{CancelToken, Classification, ResourceCategory, RiskLevel};
use prohori_database::{
    CleanupItemRow, CleanupItemState, CleanupOperationState, Database, NewCleanupItem,
};
use prohori_discovery::DetectContext;
use prohori_platform::process::ProcessProbe;
use prohori_quarantine::{Identity, QuarantineError, QuarantineStore, Slot};

use crate::api::cleanup::*;
use crate::api::discovery::{ClassificationDto, ResourceCategoryDto, RiskLevelDto};
use crate::engine::{entry_kind_dto, i, Engine};

pub const PURGE_CONFIRMATION: &str = "DELETE";

pub struct CleanupState {
    probe: Arc<dyn ProcessProbe>,
    store: Option<QuarantineStore>,
    store_error: Option<String>,
    previews: Mutex<HashMap<u64, (Preview, DetectContext)>>,
    active: Mutex<HashMap<i64, CancelToken>>,
    /// Only one mutating operation (cleanup, restore, purge) at a time.
    busy: Arc<AtomicBool>,
    next_preview: AtomicU64,
}

/// An approved, journaled operation ready to run.
///
/// The job owns the "one mutating operation at a time" lock, so the lock is
/// released whenever the job is dropped: after it runs, or if it never runs
/// (for example, if its worker thread could not be started).
pub struct CleanupJob {
    pub operation_id: i64,
    items: Vec<(Candidate, i64)>,
    ctx: DetectContext,
    cancel: CancelToken,
    _busy: Busy,
}

struct Busy(Arc<AtomicBool>);
impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl CleanupState {
    pub fn open(data_dir: &Path, probe: Arc<dyn ProcessProbe>) -> Self {
        let (store, store_error) = match QuarantineStore::open(&data_dir.join("quarantine")) {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(e.to_string())),
        };
        Self {
            probe,
            store,
            store_error,
            previews: Mutex::new(HashMap::new()),
            active: Mutex::new(HashMap::new()),
            busy: Arc::new(AtomicBool::new(false)),
            next_preview: AtomicU64::new(u64::try_from(prohori_core::now_utc_ms()).unwrap_or(1)),
        }
    }

    pub fn store_path(&self) -> Option<String> {
        self.store
            .as_ref()
            .map(|s| s.root().to_string_lossy().into_owned())
    }

    fn store(&self) -> anyhow::Result<&QuarantineStore> {
        self.store.as_ref().ok_or_else(|| {
            anyhow!(
                "quarantine is unavailable: {}",
                self.store_error.as_deref().unwrap_or("unknown reason")
            )
        })
    }

    /// Take the mutation lock. It is released when the returned guard drops,
    /// on every path (success, error or panic).
    fn acquire(&self) -> anyhow::Result<Busy> {
        self.busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Busy(self.busy.clone()))
            .map_err(|_| anyhow!("another cleanup, restore or delete is already running"))
    }

    /// Reconcile items an earlier process left mid-operation. Returns how many changed.
    pub fn reconcile(&self, db: &Database) -> anyhow::Result<usize> {
        use CleanupItemState as S;
        let stuck = db.cleanup_items_in(&[
            S::Pending,
            S::Validating,
            S::Executing,
            S::Verifying,
            S::Restoring,
            S::Purging,
        ])?;
        for row in &stuck {
            let (state, detail) = self.reconcile_item(row);
            db.set_item_state(row.id, state, Some(&detail))?;
        }
        for op in db.unfinished_operations()? {
            db.finish_operation(op, false)?;
        }
        Ok(stuck.len())
    }

    fn reconcile_item(&self, row: &CleanupItemRow) -> (CleanupItemState, String) {
        use CleanupItemState as S;
        let id = identity_of(row);
        let original = PathBuf::from(&row.original_path);
        let slot = row.quarantine_slot.as_ref().map(|d| Slot {
            dir: PathBuf::from(d),
        });
        match row.state {
            S::Pending | S::Validating => (S::Skipped, "Interrupted before it was checked; nothing was moved.".into()),
            S::Executing | S::Verifying => {
                let (Some(store), Some(slot)) = (&self.store, slot) else {
                    return (S::Skipped, "Interrupted before it was moved; nothing was moved.".into());
                };
                match store.inspect(&slot, &original) {
                    Ok((None, Some(p))) if p.same_object(&id) => {
                        (S::Quarantined, "Move completed; confirmed after restart.".into())
                    }
                    Ok((Some(o), None)) if o.same_object(&id) => {
                        let _ = store.discard_empty_slot(&slot);
                        (S::Skipped, "Interrupted before it was moved; it is still in its original place.".into())
                    }
                    Ok(_) | Err(_) => (S::RecoveryRequired, recovery_text(&original, &slot)),
                }
            }
            S::Restoring => {
                let (Some(store), Some(slot)) = (&self.store, slot) else {
                    return (S::RecoveryRequired, "Restore was interrupted and the quarantine is unavailable.".into());
                };
                let target = row.restore_target.as_ref().map(PathBuf::from).unwrap_or(original.clone());
                match store.inspect(&slot, &target) {
                    Ok((_, Some(p))) if p.same_object(&id) => {
                        (S::Quarantined, "Restore was interrupted; the item is still in quarantine.".into())
                    }
                    Ok((Some(t), None)) if t.same_object(&id) => {
                        (S::Restored, format!("Restored to {}; confirmed after restart.", target.display()))
                    }
                    _ => (S::RecoveryRequired, recovery_text(&original, &slot)),
                }
            }
            S::Purging => match slot.map(|s| s.payload()) {
                Some(p) if p.symlink_metadata().is_ok() => (
                    S::RecoveryRequired,
                    "Permanent deletion was interrupted. What remains is still in quarantine; you can delete it again.".into(),
                ),
                _ => (S::Purged, "Permanently deleted; confirmed after restart.".into()),
            },
            other => (other, row.detail.clone().unwrap_or_default()),
        }
    }
}

fn recovery_text(original: &Path, slot: &Slot) -> String {
    format!(
        "Prohori could not confirm where this item is. Check {} and {} before doing anything else.",
        original.display(),
        slot.dir.display()
    )
}

fn identity_of(row: &CleanupItemRow) -> Identity {
    Identity {
        device: row.device,
        inode: row.inode,
        kind: row.kind,
        mtime_ns: row.mtime_ns,
    }
}

impl Engine {
    pub fn prepare_cleanup_preview(
        &self,
        ctx: Option<DetectContext>,
    ) -> anyhow::Result<CleanupPreviewDto> {
        let ctx = self.detect_context(ctx)?;
        let st = &self.cleanup;
        let id = st.next_preview.fetch_add(1, Ordering::SeqCst) & ((1 << 53) - 1);
        let planner = Planner {
            ctx: &ctx,
            probe: st.probe.as_ref(),
            store_device: st.store.as_ref().map(QuarantineStore::device),
            policy: Policy::default(),
        };
        let preview = planner.preview(id);
        let dto = preview_dto(&preview, st);
        let mut map = st
            .previews
            .lock()
            .map_err(|_| anyhow!("preview lock poisoned"))?;
        map.retain(|_, (p, _)| p.created.elapsed() <= PREVIEW_TTL);
        map.insert(id, (preview, ctx));
        Ok(dto)
    }

    /// Validate an approval and journal the operation. Consumes the preview.
    pub fn approve_cleanup(&self, a: &CleanupApprovalDto) -> anyhow::Result<CleanupJob> {
        let st = &self.cleanup;
        st.store()?;
        let pid = u64::try_from(a.preview_id).map_err(|_| anyhow!("invalid preview id"))?;
        let approval = Approval {
            preview_id: pid,
            items: a.item_ids.clone(),
            acknowledged: a.acknowledged_ids.clone(),
            understands_quarantine_is_not_backup: a.understands_quarantine_is_not_backup,
        };
        let (preview, ctx) = {
            let mut map = st
                .previews
                .lock()
                .map_err(|_| anyhow!("preview lock poisoned"))?;
            let Some((preview, _)) = map.get(&pid) else {
                bail!("this preview is no longer available; review cleanup again");
            };
            match validate_approval(preview, &approval, std::time::Instant::now()) {
                Ok(_) => map
                    .remove(&pid)
                    .ok_or_else(|| anyhow!("preview vanished"))?,
                Err(e @ prohori_cleanup::ApprovalError::Expired) => {
                    map.remove(&pid);
                    bail!("{e}");
                }
                Err(e) => bail!("{e}"),
            }
        };
        let approved: Vec<Candidate> =
            validate_approval(&preview, &approval, std::time::Instant::now())
                .map_err(|e| anyhow!("{e}"))?
                .into_iter()
                .cloned()
                .collect();
        let busy = st.acquire()?;
        let new_items: Vec<NewCleanupItem> = approved
            .iter()
            .map(|c| {
                let fp = c
                    .fingerprint
                    .ok_or_else(|| anyhow!("item {} has no fingerprint", c.id))?;
                Ok(NewCleanupItem {
                    original_path: c.resource.path.to_string_lossy().into_owned(),
                    app_name: c.app_name.clone(),
                    detector_id: c.detector_id.clone(),
                    detector_version: c.detector_version.clone(),
                    classification: c.resource.classification,
                    category: c.resource.category.as_str().to_owned(),
                    kind: fp.identity.kind,
                    acknowledged: approval.acknowledged.contains(&c.id),
                    device: fp.identity.device,
                    inode: fp.identity.inode,
                    mtime_ns: fp.identity.mtime_ns,
                    parent_device: fp.parent.device,
                    parent_inode: fp.parent.inode,
                    logical_bytes: fp.logical_bytes,
                    file_count: fp.file_count,
                })
            })
            .collect::<anyhow::Result<_>>()?;
        let journaled = self.db().and_then(|mut db| {
            db.begin_cleanup(preview.created_at_ms, &new_items)
                .map_err(Into::into)
        });
        let (op, ids) = journaled?;
        let cancel = CancelToken::new();
        if let Ok(mut a) = st.active.lock() {
            a.insert(op, cancel.clone());
        }
        // Revalidation uses the rules as they are *now*: a rule removed after the
        // preview drops its item; a protect rule added after it protects the item.
        let rules = self.db()?.list_user_rules().unwrap_or_default();
        Ok(CleanupJob {
            operation_id: op,
            items: approved.into_iter().zip(ids).collect(),
            ctx: ctx.with_user_rules(rules),
            cancel,
            _busy: busy,
        })
    }

    pub fn cancel_cleanup(&self, op: i64) -> bool {
        self.cleanup
            .active
            .lock()
            .ok()
            .and_then(|a| a.get(&op).map(CancelToken::cancel))
            .is_some()
    }

    pub fn run_cleanup(&self, job: CleanupJob, mut emit: impl FnMut(CleanupEvent) -> bool) {
        let st = &self.cleanup;
        // The mutation lock is held by `job` and released when it drops at the end.
        let op = job.operation_id;
        let ev = |kind, candidate_id, state: Option<CleanupItemState>, detail: Option<String>| {
            CleanupEvent {
                kind,
                operation_id: op,
                candidate_id,
                item_state: state.map(item_state_dto),
                detail,
                operation_state: None,
                quarantined_count: 0,
                quarantined_bytes: 0,
                not_moved_count: 0,
            }
        };
        if !emit(ev(CleanupEventKind::Started, None, None, None)) {
            job.cancel.cancel();
        }
        let _ = self
            .db()
            .map(|db| db.set_operation_state(op, CleanupOperationState::Executing));
        let (mut moved, mut bytes, mut not_moved) = (0u32, 0u64, 0u32);
        for (c, item) in &job.items {
            let (state, detail) = if job.cancel.is_cancelled() {
                (
                    CleanupItemState::Skipped,
                    "Cancelled before this item; nothing was moved.".to_owned(),
                )
            } else {
                // Rules as they are right now: a protect rule added after approval
                // still stops the move; a removed review rule drops its item.
                match self
                    .db()
                    .and_then(|db| db.list_user_rules().map_err(Into::into))
                {
                    Ok(rules) => {
                        let ctx = job.ctx.clone().with_user_rules(rules);
                        let planner = Planner {
                            ctx: &ctx,
                            probe: st.probe.as_ref(),
                            store_device: st.store.as_ref().map(QuarantineStore::device),
                            policy: Policy::default(),
                        };
                        self.execute_item(&planner, op, c, *item)
                    }
                    Err(_) => (
                        CleanupItemState::Skipped,
                        "Not moved: your rules could not be loaded.".to_owned(),
                    ),
                }
            };
            let _ = self
                .db()
                .map(|db| db.set_item_state(*item, state, Some(&detail)));
            if state == CleanupItemState::Quarantined {
                moved += 1;
                bytes += c.fingerprint.map_or(0, |f| f.logical_bytes);
            } else {
                not_moved += 1;
            }
            if !emit(ev(
                CleanupEventKind::ItemFinished,
                Some(c.id),
                Some(state),
                Some(detail),
            )) {
                job.cancel.cancel();
            }
        }
        if let Ok(mut a) = st.active.lock() {
            a.remove(&op);
        }
        let final_state = self
            .db()
            .and_then(|db| {
                db.finish_operation(op, job.cancel.is_cancelled())
                    .map_err(Into::into)
            })
            .unwrap_or(CleanupOperationState::RecoveryRequired);
        let mut done = ev(CleanupEventKind::Completed, None, None, None);
        done.operation_state = Some(op_state_dto(final_state));
        done.quarantined_count = moved;
        done.quarantined_bytes = i(bytes);
        done.not_moved_count = not_moved;
        emit(done);
    }

    /// Revalidate and move one item, journaling each step before it happens.
    fn execute_item(
        &self,
        planner: &Planner<'_>,
        op: i64,
        c: &Candidate,
        item: i64,
    ) -> (CleanupItemState, String) {
        use CleanupItemState as S;
        let journal = |s: S| {
            self.db()
                .and_then(|db| db.set_item_state(item, s, None).map_err(Into::into))
        };
        if journal(S::Validating).is_err() {
            return (
                S::Skipped,
                "Could not record progress; nothing was moved.".into(),
            );
        }
        let fp = match planner.revalidate(c) {
            Ok(fp) => fp,
            Err(why) => return (S::Skipped, format!("Not moved: {why}.")),
        };
        let Ok(store) = self.cleanup.store() else {
            return (S::Skipped, "Not moved: quarantine is unavailable.".into());
        };
        let slot = store.slot_for(op, item);
        if self
            .db()
            .and_then(|db| {
                db.set_item_executing(item, &slot.dir.to_string_lossy())
                    .map_err(Into::into)
            })
            .is_err()
        {
            return (
                S::Skipped,
                "Could not record progress; nothing was moved.".into(),
            );
        }
        match store.move_in(&c.resource.path, &fp.identity, &fp.parent, &slot) {
            Ok(_) => {}
            Err(QuarantineError::Changed(why)) => {
                return (S::Skipped, format!("Not moved: {why}."))
            }
            Err(e) => {
                // Make sure nothing was left half-done.
                return match store.inspect(&slot, &c.resource.path) {
                    Ok((Some(o), None)) if o.same_object(&fp.identity) => {
                        (S::Failed, format!("Not moved: {e}."))
                    }
                    _ => (S::RecoveryRequired, recovery_text(&c.resource.path, &slot)),
                };
            }
        }
        let _ = journal(S::Verifying);
        match store.inspect(&slot, &c.resource.path) {
            Ok((None, Some(p))) if p.same_object(&fp.identity) => {
                (S::Quarantined, "Moved to quarantine.".into())
            }
            _ => (S::RecoveryRequired, recovery_text(&c.resource.path, &slot)),
        }
    }

    pub fn list_quarantine(&self) -> anyhow::Result<Vec<QuarantineItemDto>> {
        use CleanupItemState as S;
        Ok(self
            .db()?
            .cleanup_items_in(&[
                S::Quarantined,
                S::RecoveryRequired,
                S::Restoring,
                S::Purging,
            ])?
            .iter()
            .map(|r| QuarantineItemDto {
                id: r.id,
                operation_id: r.operation_id,
                original_path: r.original_path.clone(),
                app_name: r.app_name.clone(),
                classification: match r.classification {
                    Classification::VerifiedDisposable => ClassificationDto::VerifiedDisposable,
                    _ => ClassificationDto::ReviewRequired,
                },
                kind: entry_kind_dto(r.kind),
                logical_bytes: i(r.logical_bytes),
                file_count: i(r.file_count),
                state: item_state_dto(r.state),
                detail: r.detail.clone(),
                quarantined_at_ms: r.quarantined_at_ms,
            })
            .collect())
    }

    pub fn restore_quarantined(
        &self,
        ids: &[i64],
        policy: RestoreConflictPolicyDto,
    ) -> anyhow::Result<Vec<ItemOutcomeDto>> {
        use CleanupItemState as S;
        let st = &self.cleanup;
        let store = st.store()?;
        let _busy = st.acquire()?;
        let mut out = Vec::new();
        for &id in ids {
            let row = self.db()?.cleanup_item(id)?;
            let outcome = |state, success, message: String, path: Option<String>| ItemOutcomeDto {
                item_id: id,
                success,
                state: item_state_dto(state),
                message,
                path,
            };
            if row.state != S::Quarantined {
                out.push(outcome(
                    row.state,
                    false,
                    "Only items in quarantine can be restored.".into(),
                    None,
                ));
                continue;
            }
            let Some(slot) = row.quarantine_slot.as_ref().map(|d| Slot {
                dir: PathBuf::from(d),
            }) else {
                out.push(outcome(
                    row.state,
                    false,
                    "No quarantine location is recorded for this item.".into(),
                    None,
                ));
                continue;
            };
            let expected = identity_of(&row);
            let original = PathBuf::from(&row.original_path);
            let mut target = original.clone();
            self.db()?
                .set_item_restoring(id, &target.to_string_lossy())?;
            let mut result = store.restore(&slot, &expected, &target);
            if matches!(result, Err(QuarantineError::Conflict(_)))
                && policy == RestoreConflictPolicyDto::RestoreAlongside
            {
                target = alongside(&original);
                self.db()?
                    .set_item_restoring(id, &target.to_string_lossy())?;
                result = store.restore(&slot, &expected, &target);
            }
            let db = self.db()?;
            match result {
                Ok(()) => {
                    let msg = if target == original {
                        "Restored to its original location.".to_owned()
                    } else {
                        format!("The original location was occupied, so it was restored alongside as {}.", target.display())
                    };
                    db.set_item_state(id, S::Restored, Some(&msg))?;
                    out.push(outcome(
                        S::Restored,
                        true,
                        msg,
                        Some(target.to_string_lossy().into_owned()),
                    ));
                }
                Err(e) => {
                    let still_there = store
                        .inspect(&slot, &target)
                        .is_ok_and(|(_, p)| p.is_some_and(|p| p.same_object(&expected)));
                    let (state, msg) = if still_there {
                        (
                            S::Quarantined,
                            format!("Not restored: {e}. It is still in quarantine."),
                        )
                    } else {
                        (S::RecoveryRequired, recovery_text(&target, &slot))
                    };
                    db.set_item_state(id, state, Some(&msg))?;
                    out.push(outcome(state, false, msg, None));
                }
            }
        }
        Ok(out)
    }

    pub fn purge_quarantined(
        &self,
        ids: &[i64],
        confirmation: &str,
    ) -> anyhow::Result<Vec<ItemOutcomeDto>> {
        use CleanupItemState as S;
        if confirmation != PURGE_CONFIRMATION {
            bail!("type {PURGE_CONFIRMATION} to confirm permanent deletion");
        }
        let st = &self.cleanup;
        let store = st.store()?;
        let _busy = st.acquire()?;
        let mut out = Vec::new();
        for &id in ids {
            let row = self.db()?.cleanup_item(id)?;
            let outcome = |state, success, message: String| ItemOutcomeDto {
                item_id: id,
                success,
                state: item_state_dto(state),
                message,
                path: None,
            };
            let slot = row.quarantine_slot.as_ref().map(|d| Slot {
                dir: PathBuf::from(d),
            });
            let (true, Some(slot)) = (
                matches!(row.state, S::Quarantined | S::RecoveryRequired),
                slot,
            ) else {
                out.push(outcome(
                    row.state,
                    false,
                    "Only items in quarantine can be deleted permanently.".into(),
                ));
                continue;
            };
            self.db()?.set_item_state(id, S::Purging, None)?;
            let res = store.purge(&slot, &identity_of(&row));
            let db = self.db()?;
            match res {
                Ok(()) => {
                    db.set_item_state(id, S::Purged, Some("Permanently deleted."))?;
                    out.push(outcome(S::Purged, true, "Permanently deleted.".into()));
                }
                Err(e) => {
                    let msg = format!("Not deleted: {e}.");
                    db.set_item_state(id, row.state, Some(&msg))?;
                    out.push(outcome(row.state, false, msg));
                }
            }
        }
        Ok(out)
    }
}

/// `<name>.prohori-restored-<unix seconds>` next to the original.
fn alongside(original: &Path) -> PathBuf {
    let name = original
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let secs = prohori_core::now_utc_ms() / 1000;
    original.with_file_name(format!("{name}.prohori-restored-{secs}"))
}

fn item_state_dto(s: CleanupItemState) -> CleanupItemStateDto {
    use CleanupItemState as S;
    match s {
        S::Pending => CleanupItemStateDto::Pending,
        S::Validating => CleanupItemStateDto::Validating,
        S::Executing => CleanupItemStateDto::Executing,
        S::Verifying => CleanupItemStateDto::Verifying,
        S::Quarantined => CleanupItemStateDto::Quarantined,
        S::Skipped => CleanupItemStateDto::Skipped,
        S::Failed => CleanupItemStateDto::Failed,
        S::RecoveryRequired => CleanupItemStateDto::RecoveryRequired,
        S::Restoring => CleanupItemStateDto::Restoring,
        S::Restored => CleanupItemStateDto::Restored,
        S::Purging => CleanupItemStateDto::Purging,
        S::Purged => CleanupItemStateDto::Purged,
    }
}

fn op_state_dto(s: CleanupOperationState) -> CleanupOperationStateDto {
    use CleanupOperationState as S;
    match s {
        S::Pending => CleanupOperationStateDto::Pending,
        S::Validating => CleanupOperationStateDto::Validating,
        S::Executing => CleanupOperationStateDto::Executing,
        S::Verifying => CleanupOperationStateDto::Verifying,
        S::Completed => CleanupOperationStateDto::Completed,
        S::Failed => CleanupOperationStateDto::Failed,
        S::PartiallyCompleted => CleanupOperationStateDto::PartiallyCompleted,
        S::Cancelled => CleanupOperationStateDto::Cancelled,
        S::RecoveryRequired => CleanupOperationStateDto::RecoveryRequired,
    }
}

fn preview_dto(p: &Preview, st: &CleanupState) -> CleanupPreviewDto {
    let ttl_ms = i64::try_from(PREVIEW_TTL.as_millis()).unwrap_or(i64::MAX);
    CleanupPreviewDto {
        preview_id: i64::try_from(p.id).unwrap_or(i64::MAX),
        created_at_ms: p.created_at_ms,
        expires_at_ms: p.created_at_ms.saturating_add(ttl_ms),
        candidates: p
            .candidates
            .iter()
            .map(|c| {
                let r = &c.resource;
                CleanupCandidateDto {
                    id: c.id,
                    app_name: c.app_name.clone(),
                    detector_id: c.detector_id.clone(),
                    path: r.path.to_string_lossy().into_owned(),
                    kind: entry_kind_dto(c.fingerprint.map_or(r.kind, |f| f.identity.kind)),
                    classification: match r.classification {
                        Classification::VerifiedDisposable => ClassificationDto::VerifiedDisposable,
                        Classification::ReviewRequired => ClassificationDto::ReviewRequired,
                        Classification::Unknown => ClassificationDto::Unknown,
                        Classification::Protected => ClassificationDto::Protected,
                    },
                    category: category_dto(r.category),
                    risk: match r.risk {
                        RiskLevel::Low => RiskLevelDto::Low,
                        RiskLevel::Medium => RiskLevelDto::Medium,
                        RiskLevel::High => RiskLevelDto::High,
                        RiskLevel::Critical => RiskLevelDto::Critical,
                    },
                    evidence_summary: r.evidence.summary.clone(),
                    source_url: r.evidence.source_url.clone(),
                    policy_notes: r.policy_notes.clone(),
                    logical_bytes: c.fingerprint.map(|f| i(f.logical_bytes)),
                    file_count: c.fingerprint.map(|f| i(f.file_count)),
                    blockers: c
                        .blockers
                        .iter()
                        .map(|b| b.message(&c.app_name))
                        .chain(
                            (c.fingerprint.is_none() && c.blockers.is_empty())
                                .then(|| "It could not be verified.".to_owned()),
                        )
                        .collect(),
                    requires_acknowledgement: c.requires_acknowledgement,
                    selected_by_default: c.selected_by_default,
                    method: "Move to Prohori's quarantine".into(),
                    recovery: "Restorable from Quarantine until you delete it permanently.".into(),
                    consequences: c.consequences.clone(),
                }
            })
            .collect(),
        not_offered_protected: p.not_offered.protected,
        not_offered_unknown: p.not_offered.unknown,
        not_offered_high_risk_review: p.not_offered.high_risk_review,
        quarantine_available: st.store.is_some(),
        quarantine_path: st.store_path(),
    }
}

fn category_dto(c: ResourceCategory) -> ResourceCategoryDto {
    match c {
        ResourceCategory::Credentials => ResourceCategoryDto::Credentials,
        ResourceCategory::Configuration => ResourceCategoryDto::Configuration,
        ResourceCategory::AiSessions => ResourceCategoryDto::AiSessions,
        ResourceCategory::UserContent => ResourceCategoryDto::UserContent,
        ResourceCategory::Extensions => ResourceCategoryDto::Extensions,
        ResourceCategory::AiModels => ResourceCategoryDto::AiModels,
        ResourceCategory::Installation => ResourceCategoryDto::Installation,
        ResourceCategory::Logs => ResourceCategoryDto::Logs,
        ResourceCategory::Cache => ResourceCategoryDto::Cache,
        ResourceCategory::ApplicationState => ResourceCategoryDto::ApplicationState,
        ResourceCategory::UserSelected => ResourceCategoryDto::UserSelected,
        ResourceCategory::Unrecognized => ResourceCategoryDto::Unrecognized,
    }
}

// These tests move files through the quarantine store, which exists on Linux
// and macOS. On Windows the store is unsupported by design (no identity checks
// or handle-relative moves yet), so cleanup is refused there instead; that
// refusal is what `windows_tests` checks.
#[cfg(all(test, unix))]
mod tests;

#[cfg(all(test, windows))]
mod windows_tests {
    use std::sync::Arc;

    use prohori_platform::process::{FixedProcessProbe, ProcessCheck};

    use crate::api::cleanup::CleanupApprovalDto;
    use crate::engine::Engine;

    #[test]
    fn cleanup_is_refused_where_quarantine_is_unsupported() {
        let t = tempfile::tempdir().expect("tempdir");
        let home = t.path().join("home");
        let cache = home.join(".claude").join("cache");
        std::fs::create_dir_all(&cache).expect("mkdir");
        std::fs::write(cache.join("changelog.md"), [7u8; 300]).expect("write");
        let (engine, _) = Engine::open_with(
            &t.path().join("data"),
            Arc::new(FixedProcessProbe(ProcessCheck::NotRunning)),
        )
        .expect("open");
        let p = engine
            .prepare_cleanup_preview(Some(crate::test_support::host_ctx(&home)))
            .expect("preview");
        assert!(!p.quarantine_available);
        let ids: Vec<u32> = p.candidates.iter().map(|c| c.id).collect();
        let err = engine
            .approve_cleanup(&CleanupApprovalDto {
                preview_id: p.preview_id,
                item_ids: ids,
                acknowledged_ids: vec![],
                understands_quarantine_is_not_backup: true,
            })
            .err()
            .expect("approval must be refused");
        assert!(
            err.to_string().contains("quarantine is unavailable"),
            "{err}"
        );
        assert!(cache.join("changelog.md").exists(), "nothing was moved");
    }
}
