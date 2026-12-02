//! Cleanup journal. Each state change is committed *before* the filesystem
//! action it describes, so a restart can reconcile what really happened.

use prohori_core::{Classification, ENGINE_VERSION, EntryKind, ProhoriError, Result, now_utc_ms};
use rusqlite::{OptionalExtension, Row, params};

use crate::{Database, db_err};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CleanupOperationState {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CleanupItemState {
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

macro_rules! str_enum {
    ($t:ty { $($v:ident => $s:literal),+ $(,)? }) => {
        impl $t {
            pub fn as_str(self) -> &'static str { match self { $(Self::$v => $s),+ } }
            pub fn parse(s: &str) -> Option<Self> { match s { $($s => Some(Self::$v),)+ _ => None } }
            pub const ALL: &'static [Self] = &[$(Self::$v),+];
        }
    };
}
str_enum!(CleanupOperationState {
    Pending => "pending", Validating => "validating", Executing => "executing", Verifying => "verifying",
    Completed => "completed", Failed => "failed", PartiallyCompleted => "partially_completed",
    Cancelled => "cancelled", RecoveryRequired => "recovery_required",
});
str_enum!(CleanupItemState {
    Pending => "pending", Validating => "validating", Executing => "executing", Verifying => "verifying",
    Quarantined => "quarantined", Skipped => "skipped", Failed => "failed", RecoveryRequired => "recovery_required",
    Restoring => "restoring", Restored => "restored", Purging => "purging", Purged => "purged",
});

/// An approved item, recorded before execution starts.
#[derive(Clone, Debug)]
pub struct NewCleanupItem {
    pub original_path: String,
    pub app_name: String,
    pub detector_id: String,
    pub detector_version: String,
    pub classification: Classification,
    pub category: String,
    pub kind: EntryKind,
    pub acknowledged: bool,
    pub device: u64,
    pub inode: u64,
    pub mtime_ns: i64,
    pub parent_device: u64,
    pub parent_inode: u64,
    pub logical_bytes: u64,
    pub file_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupItemRow {
    pub id: i64,
    pub operation_id: i64,
    pub original_path: String,
    pub app_name: String,
    pub detector_id: String,
    pub classification: Classification,
    pub category: String,
    pub kind: EntryKind,
    pub device: u64,
    pub inode: u64,
    pub mtime_ns: i64,
    pub logical_bytes: u64,
    pub file_count: u64,
    pub state: CleanupItemState,
    pub detail: Option<String>,
    pub quarantine_slot: Option<String>,
    pub quarantined_at_ms: Option<i64>,
    pub restore_target: Option<String>,
    pub restored_at_ms: Option<i64>,
}

// SQLite integers are i64; device/inode numbers are stored bit-for-bit.
#[allow(clippy::cast_possible_wrap)]
fn s64(v: u64) -> i64 {
    v as i64
}
#[allow(clippy::cast_sign_loss)]
fn u64_of(v: i64) -> u64 {
    v as u64
}
fn clamp(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

const ITEM_COLS: &str =
    "id, operation_id, original_path, app_name, detector_id, classification, category, kind,
    identity_device, identity_inode, identity_mtime_ns, logical_bytes, file_count, state, detail,
    quarantine_slot, quarantined_at_ms, restore_target, restored_at_ms";

fn item_row(r: &Row<'_>) -> rusqlite::Result<CleanupItemRow> {
    let class: String = r.get(5)?;
    let kind: String = r.get(7)?;
    let state: String = r.get(13)?;
    Ok(CleanupItemRow {
        id: r.get(0)?,
        operation_id: r.get(1)?,
        original_path: r.get(2)?,
        app_name: r.get(3)?,
        detector_id: r.get(4)?,
        // CHECK constraints guarantee these parse; fall back to the safest reading.
        classification: Classification::parse(&class).unwrap_or(Classification::Protected),
        category: r.get(6)?,
        kind: EntryKind::parse(&kind).unwrap_or(EntryKind::Other),
        device: u64_of(r.get(8)?),
        inode: u64_of(r.get(9)?),
        mtime_ns: r.get(10)?,
        logical_bytes: u64::try_from(r.get::<_, i64>(11)?).unwrap_or(0),
        file_count: u64::try_from(r.get::<_, i64>(12)?).unwrap_or(0),
        state: CleanupItemState::parse(&state).unwrap_or(CleanupItemState::RecoveryRequired),
        detail: r.get(14)?,
        quarantine_slot: r.get(15)?,
        quarantined_at_ms: r.get(16)?,
        restore_target: r.get(17)?,
        restored_at_ms: r.get(18)?,
    })
}

impl Database {
    /// Record an approved operation and its items (all `pending`) in one transaction.
    pub fn begin_cleanup(
        &mut self,
        preview_created_at_ms: i64,
        items: &[NewCleanupItem],
    ) -> Result<(i64, Vec<i64>)> {
        if items.is_empty() {
            return Err(ProhoriError::InvalidOptions("no items to clean".into()));
        }
        let now = now_utc_ms();
        let tx = self.conn_mut().transaction().map_err(db_err)?;
        tx.execute(
            "INSERT INTO cleanup_operations (state, created_at_ms, preview_created_at_ms, engine_version) VALUES ('pending', ?1, ?2, ?3)",
            params![now, preview_created_at_ms, ENGINE_VERSION],
        )
        .map_err(db_err)?;
        let op = tx.last_insert_rowid();
        let mut ids = Vec::with_capacity(items.len());
        for (pos, i) in items.iter().enumerate() {
            tx.execute(
                "INSERT INTO cleanup_items (operation_id, position, original_path, app_name, detector_id, detector_version,
                    classification, category, kind, acknowledged, identity_device, identity_inode, identity_mtime_ns,
                    parent_device, parent_inode, logical_bytes, file_count, state, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, 'pending', ?18)",
                params![op, pos as i64, i.original_path, i.app_name, i.detector_id, i.detector_version,
                    i.classification.as_str(), i.category, i.kind.as_str(), i.acknowledged, s64(i.device), s64(i.inode),
                    i.mtime_ns, s64(i.parent_device), s64(i.parent_inode), clamp(i.logical_bytes), clamp(i.file_count), now],
            )
            .map_err(db_err)?;
            ids.push(tx.last_insert_rowid());
        }
        tx.commit().map_err(db_err)?;
        Ok((op, ids))
    }

    pub fn set_operation_state(&self, op: i64, state: CleanupOperationState) -> Result<()> {
        self.conn()
            .execute(
                "UPDATE cleanup_operations SET state = ?2 WHERE id = ?1",
                params![op, state.as_str()],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn set_item_state(
        &self,
        item: i64,
        state: CleanupItemState,
        detail: Option<&str>,
    ) -> Result<()> {
        let now = now_utc_ms();
        let n = self
            .conn()
            .execute(
                "UPDATE cleanup_items SET state = ?2, detail = COALESCE(?3, detail), updated_at_ms = ?4,
                    quarantined_at_ms = CASE WHEN ?2 = 'quarantined' AND quarantined_at_ms IS NULL THEN ?4 ELSE quarantined_at_ms END,
                    restored_at_ms = CASE WHEN ?2 = 'restored' THEN ?4 ELSE restored_at_ms END,
                    purged_at_ms = CASE WHEN ?2 = 'purged' THEN ?4 ELSE purged_at_ms END
                 WHERE id = ?1",
                params![item, state.as_str(), detail, now],
            )
            .map_err(db_err)?;
        if n == 1 {
            Ok(())
        } else {
            Err(ProhoriError::NotFound(format!("cleanup item {item}")))
        }
    }

    /// Record the slot *before* moving anything into it.
    pub fn set_item_executing(&self, item: i64, slot: &str) -> Result<()> {
        self.conn()
            .execute(
                "UPDATE cleanup_items SET state = 'executing', quarantine_slot = ?2, updated_at_ms = ?3 WHERE id = ?1",
                params![item, slot, now_utc_ms()],
            )
            .map_err(db_err)?;
        Ok(())
    }

    /// Record the restore target *before* moving anything back.
    pub fn set_item_restoring(&self, item: i64, target: &str) -> Result<()> {
        self.conn()
            .execute(
                "UPDATE cleanup_items SET state = 'restoring', restore_target = ?2, updated_at_ms = ?3 WHERE id = ?1",
                params![item, target, now_utc_ms()],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn cleanup_item(&self, item: i64) -> Result<CleanupItemRow> {
        self.conn()
            .query_row(
                &format!("SELECT {ITEM_COLS} FROM cleanup_items WHERE id = ?1"),
                params![item],
                item_row,
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| ProhoriError::NotFound(format!("cleanup item {item}")))
    }

    pub fn cleanup_items_in(&self, states: &[CleanupItemState]) -> Result<Vec<CleanupItemRow>> {
        let list = states
            .iter()
            .map(|s| format!("'{}'", s.as_str()))
            .collect::<Vec<_>>()
            .join(",");
        let mut stmt = self
            .conn()
            .prepare(&format!(
                "SELECT {ITEM_COLS} FROM cleanup_items WHERE state IN ({list}) ORDER BY COALESCE(quarantined_at_ms, updated_at_ms) DESC, id DESC"
            ))
            .map_err(db_err)?;
        stmt.query_map([], item_row)
            .map_err(db_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_err)
    }

    pub fn cleanup_items_of(&self, op: i64) -> Result<Vec<CleanupItemRow>> {
        let mut stmt = self
            .conn()
            .prepare(&format!(
                "SELECT {ITEM_COLS} FROM cleanup_items WHERE operation_id = ?1 ORDER BY position"
            ))
            .map_err(db_err)?;
        stmt.query_map(params![op], item_row)
            .map_err(db_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_err)
    }

    /// Derive and store an operation's final state from its items.
    pub fn finish_operation(&self, op: i64, cancelled: bool) -> Result<CleanupOperationState> {
        let items = self.cleanup_items_of(op)?;
        let count = |s: CleanupItemState| items.iter().filter(|i| i.state == s).count();
        let moved = items
            .iter()
            .filter(|i| {
                matches!(
                    i.state,
                    CleanupItemState::Quarantined
                        | CleanupItemState::Restored
                        | CleanupItemState::Purged
                        | CleanupItemState::Restoring
                        | CleanupItemState::Purging
                )
            })
            .count();
        let unfinished = items
            .iter()
            .filter(|i| {
                matches!(
                    i.state,
                    CleanupItemState::Pending
                        | CleanupItemState::Validating
                        | CleanupItemState::Executing
                        | CleanupItemState::Verifying
                )
            })
            .count();
        let state = if count(CleanupItemState::RecoveryRequired) > 0 || unfinished > 0 {
            CleanupOperationState::RecoveryRequired
        } else if moved == items.len() {
            CleanupOperationState::Completed
        } else if cancelled && moved == 0 {
            CleanupOperationState::Cancelled
        } else if moved == 0 {
            CleanupOperationState::Failed
        } else {
            CleanupOperationState::PartiallyCompleted
        };
        self.conn()
            .execute(
                "UPDATE cleanup_operations SET state = ?2, finished_at_ms = ?3 WHERE id = ?1",
                params![op, state.as_str(), now_utc_ms()],
            )
            .map_err(db_err)?;
        Ok(state)
    }

    /// Operations left in a non-terminal state by an earlier process.
    pub fn unfinished_operations(&self) -> Result<Vec<i64>> {
        let mut stmt = self
            .conn()
            .prepare("SELECT id FROM cleanup_operations WHERE state IN ('pending','validating','executing','verifying')")
            .map_err(db_err)?;
        stmt.query_map([], |r| r.get(0))
            .map_err(db_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: &str, class: Classification) -> NewCleanupItem {
        NewCleanupItem {
            original_path: path.into(),
            app_name: "Claude Code".into(),
            detector_id: "anthropic.claude-code".into(),
            detector_version: "1.0.0".into(),
            classification: class,
            category: "cache".into(),
            kind: EntryKind::Directory,
            acknowledged: false,
            device: u64::MAX - 1,
            inode: 1 << 63,
            mtime_ns: 1_700_000_000_000_000_000,
            parent_device: 5,
            parent_inode: 6,
            logical_bytes: 300,
            file_count: 1,
        }
    }

    #[test]
    fn journal_round_trip_and_final_states() {
        let mut db = Database::open_in_memory().expect("db");
        let (op, ids) = db
            .begin_cleanup(
                1,
                &[
                    item("/h/.claude/cache", Classification::VerifiedDisposable),
                    item("/h/.claude/debug", Classification::ReviewRequired),
                ],
            )
            .expect("begin");
        let row = db.cleanup_item(ids[0]).expect("row");
        assert_eq!(
            (row.device, row.inode),
            (u64::MAX - 1, 1 << 63),
            "identity stored bit-for-bit"
        );
        assert_eq!(row.state, CleanupItemState::Pending);

        db.set_item_executing(ids[0], "/q/op-1-item-1")
            .expect("exec");
        db.set_item_state(ids[0], CleanupItemState::Quarantined, None)
            .expect("q");
        db.set_item_state(ids[1], CleanupItemState::Skipped, Some("changed"))
            .expect("s");
        assert_eq!(
            db.finish_operation(op, false).expect("finish"),
            CleanupOperationState::PartiallyCompleted
        );
        let q = db
            .cleanup_items_in(&[CleanupItemState::Quarantined])
            .expect("list");
        assert_eq!(q.len(), 1);
        assert!(q[0].quarantined_at_ms.is_some());
        assert_eq!(q[0].quarantine_slot.as_deref(), Some("/q/op-1-item-1"));
    }

    #[test]
    fn unfinished_items_force_recovery_state() {
        let mut db = Database::open_in_memory().expect("db");
        let (op, ids) = db
            .begin_cleanup(1, &[item("/a", Classification::VerifiedDisposable)])
            .expect("begin");
        db.set_item_executing(ids[0], "/q/s").expect("exec");
        assert_eq!(db.unfinished_operations().expect("u"), vec![op]);
        assert_eq!(
            db.finish_operation(op, false).expect("f"),
            CleanupOperationState::RecoveryRequired
        );
    }

    #[test]
    fn protected_or_unknown_can_never_be_journaled() {
        let mut db = Database::open_in_memory().expect("db");
        for c in [Classification::Protected, Classification::Unknown] {
            assert!(
                db.begin_cleanup(1, &[item("/x", c)]).is_err(),
                "{c:?} must be rejected by the schema"
            );
        }
        assert!(
            db.cleanup_items_in(CleanupItemState::ALL)
                .expect("list")
                .is_empty(),
            "failed insert rolled back"
        );
    }

    #[test]
    fn empty_and_cancelled() {
        let mut db = Database::open_in_memory().expect("db");
        assert!(db.begin_cleanup(1, &[]).is_err());
        let (op, ids) = db
            .begin_cleanup(1, &[item("/a", Classification::VerifiedDisposable)])
            .expect("begin");
        db.set_item_state(ids[0], CleanupItemState::Skipped, Some("cancelled"))
            .expect("s");
        assert_eq!(
            db.finish_operation(op, true).expect("f"),
            CleanupOperationState::Cancelled
        );
    }
}
