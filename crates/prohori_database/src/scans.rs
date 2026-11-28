use prohori_core::{
    ENGINE_VERSION, EntryKind, EntrySummary, IssueKind, ProhoriError, Result, ScanIssue,
    ScanReport, ScanStatus, ScanTotals, now_utc_ms,
};
use rusqlite::{OptionalExtension, Row, params};

use crate::{Database, db_err};

/// One row of scan history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanSessionRow {
    pub id: i64,
    pub root_path: String,
    pub status: ScanStatus,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
    pub duration_ms: Option<i64>,
    pub totals: ScanTotals,
    pub error_message: Option<String>,
    pub engine_version: String,
}

const SESSION_COLS: &str = "id, root_path, status, started_at_ms, finished_at_ms, duration_ms,
    files, directories, symlinks, other_entries, logical_bytes, allocated_bytes,
    hardlink_duplicates, issue_count, error_message, engine_version";

fn to_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}
fn to_u64(v: i64) -> u64 {
    u64::try_from(v).unwrap_or(0)
}

fn session_from_row(r: &Row<'_>) -> rusqlite::Result<ScanSessionRow> {
    let status: String = r.get(2)?;
    Ok(ScanSessionRow {
        id: r.get(0)?,
        root_path: r.get(1)?,
        status: ScanStatus::parse(&status).unwrap_or(ScanStatus::Failed),
        started_at_ms: r.get(3)?,
        finished_at_ms: r.get(4)?,
        duration_ms: r.get(5)?,
        totals: ScanTotals {
            files: to_u64(r.get(6)?),
            directories: to_u64(r.get(7)?),
            symlinks: to_u64(r.get(8)?),
            other_entries: to_u64(r.get(9)?),
            logical_bytes: to_u64(r.get(10)?),
            allocated_bytes: r.get::<_, Option<i64>>(11)?.map(to_u64),
            hardlink_duplicates: to_u64(r.get(12)?),
            issues: to_u64(r.get(13)?),
        },
        error_message: r.get(14)?,
        engine_version: r.get(15)?,
    })
}

impl Database {
    /// Record that a scan has started. Returns the new session id.
    pub fn begin_scan(&self, root_path: &str) -> Result<i64> {
        self.conn()
            .execute(
                "INSERT INTO scan_sessions (root_path, status, started_at_ms, engine_version)
                 VALUES (?1, 'running', ?2, ?3)",
                params![root_path, now_utc_ms(), ENGINE_VERSION],
            )
            .map_err(db_err)?;
        Ok(self.conn().last_insert_rowid())
    }

    /// Persist a finished (completed or cancelled) report in one transaction.
    pub fn finish_scan(&mut self, id: i64, report: &ScanReport) -> Result<()> {
        let tx = self.conn_mut().transaction().map_err(db_err)?;
        let t = &report.totals;
        let changed = tx
            .execute(
                "UPDATE scan_sessions SET status = ?2, finished_at_ms = ?3, duration_ms = ?4,
                    files = ?5, directories = ?6, symlinks = ?7, other_entries = ?8,
                    logical_bytes = ?9, allocated_bytes = ?10, hardlink_duplicates = ?11,
                    issue_count = ?12
                 WHERE id = ?1 AND status = 'running'",
                params![
                    id,
                    report.status.as_str(),
                    now_utc_ms(),
                    to_i64(report.duration_ms),
                    to_i64(t.files),
                    to_i64(t.directories),
                    to_i64(t.symlinks),
                    to_i64(t.other_entries),
                    to_i64(t.logical_bytes),
                    t.allocated_bytes.map(to_i64),
                    to_i64(t.hardlink_duplicates),
                    to_i64(t.issues),
                ],
            )
            .map_err(db_err)?;
        if changed != 1 {
            return Err(ProhoriError::NotFound(format!("running scan session {id}")));
        }
        {
            let mut ins = tx
                .prepare(
                    "INSERT INTO scan_entries
                     (session_id, list, rank, path, kind, logical_bytes, allocated_bytes, file_count, complete)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                )
                .map_err(db_err)?;
            for (list, entries) in [
                ("root_child", &report.root_children),
                ("top_file", &report.top_files),
                ("top_dir", &report.top_dirs),
            ] {
                for (rank, e) in entries.iter().enumerate() {
                    ins.execute(params![
                        id,
                        list,
                        i64::try_from(rank).unwrap_or(i64::MAX),
                        e.path,
                        e.kind.as_str(),
                        to_i64(e.logical_bytes),
                        e.allocated_bytes.map(to_i64),
                        to_i64(e.file_count),
                        e.complete,
                    ])
                    .map_err(db_err)?;
                }
            }
            let mut ins = tx
                .prepare(
                    "INSERT INTO scan_issues (session_id, kind, path, message) VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(db_err)?;
            for i in &report.issues {
                ins.execute(params![id, i.kind.as_str(), i.path, i.message])
                    .map_err(db_err)?;
            }
        }
        tx.commit().map_err(db_err)
    }

    pub fn fail_scan(&self, id: i64, message: &str) -> Result<()> {
        self.conn()
            .execute(
                "UPDATE scan_sessions SET status = 'failed', finished_at_ms = ?2, error_message = ?3
                 WHERE id = ?1 AND status = 'running'",
                params![id, now_utc_ms(), message],
            )
            .map_err(db_err)?;
        Ok(())
    }

    /// Startup reconciliation: any session still `running` belongs to an engine
    /// that stopped without finishing it. Returns the number of sessions marked.
    pub fn mark_interrupted_scans(&self) -> Result<usize> {
        self.conn()
            .execute(
                "UPDATE scan_sessions SET status = 'interrupted', finished_at_ms = ?1
                 WHERE status = 'running'",
                params![now_utc_ms()],
            )
            .map_err(db_err)
    }

    pub fn list_scans(&self, limit: u32) -> Result<Vec<ScanSessionRow>> {
        let mut stmt = self
            .conn()
            .prepare(&format!(
                "SELECT {SESSION_COLS} FROM scan_sessions ORDER BY started_at_ms DESC, id DESC LIMIT ?1"
            ))
            .map_err(db_err)?;
        stmt.query_map(params![limit], session_from_row)
            .map_err(db_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_err)
    }

    pub fn get_scan(&self, id: i64) -> Result<ScanSessionRow> {
        self.conn()
            .query_row(
                &format!("SELECT {SESSION_COLS} FROM scan_sessions WHERE id = ?1"),
                params![id],
                session_from_row,
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| ProhoriError::NotFound(format!("scan session {id}")))
    }
}

/// Rebuild a stored report.
pub fn load_report(db: &Database, id: i64) -> Result<(ScanSessionRow, ScanReport)> {
    let session = db.get_scan(id)?;
    let mut stmt = db
        .conn()
        .prepare(
            "SELECT list, path, kind, logical_bytes, allocated_bytes, file_count, complete
             FROM scan_entries WHERE session_id = ?1 ORDER BY list, rank",
        )
        .map_err(db_err)?;
    let mut root_children = Vec::new();
    let mut top_files = Vec::new();
    let mut top_dirs = Vec::new();
    let rows = stmt
        .query_map(params![id], |r| {
            let list: String = r.get(0)?;
            let kind: String = r.get(2)?;
            Ok((
                list,
                EntrySummary {
                    path: r.get(1)?,
                    kind: EntryKind::parse(&kind).unwrap_or(EntryKind::Other),
                    logical_bytes: to_u64(r.get(3)?),
                    allocated_bytes: r.get::<_, Option<i64>>(4)?.map(to_u64),
                    file_count: to_u64(r.get(5)?),
                    complete: r.get(6)?,
                },
            ))
        })
        .map_err(db_err)?;
    for row in rows {
        let (list, e) = row.map_err(db_err)?;
        match list.as_str() {
            "root_child" => root_children.push(e),
            "top_file" => top_files.push(e),
            _ => top_dirs.push(e),
        }
    }
    let mut stmt = db
        .conn()
        .prepare("SELECT kind, path, message FROM scan_issues WHERE session_id = ?1 ORDER BY id")
        .map_err(db_err)?;
    let issues = stmt
        .query_map(params![id], |r| {
            let kind: String = r.get(0)?;
            Ok(ScanIssue {
                kind: IssueKind::parse(&kind).unwrap_or(IssueKind::Io),
                path: r.get(1)?,
                message: r.get(2)?,
            })
        })
        .map_err(db_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_err)?;
    let report = ScanReport {
        root: session.root_path.clone(),
        status: session.status,
        totals: session.totals,
        root_children,
        top_files,
        top_dirs,
        issues,
        duration_ms: session.duration_ms.map_or(0, to_u64),
    };
    Ok((session, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, kind: EntryKind, size: u64) -> EntrySummary {
        EntrySummary {
            path: path.into(),
            kind,
            logical_bytes: size,
            allocated_bytes: Some(size + 1),
            file_count: 1,
            complete: true,
        }
    }

    fn sample() -> ScanReport {
        ScanReport {
            root: "/r".into(),
            status: ScanStatus::Completed,
            totals: ScanTotals {
                files: 3,
                directories: 1,
                logical_bytes: 60,
                allocated_bytes: Some(63),
                issues: 1,
                ..ScanTotals::default()
            },
            root_children: vec![entry("/r/a", EntryKind::Directory, 50)],
            top_files: vec![
                entry("/r/a/x", EntryKind::File, 40),
                entry("/r/y", EntryKind::File, 10),
            ],
            top_dirs: vec![entry("/r/a", EntryKind::Directory, 50)],
            issues: vec![ScanIssue {
                kind: IssueKind::PermissionDenied,
                path: "/r/locked".into(),
                message: "denied".into(),
            }],
            duration_ms: 12,
        }
    }

    #[test]
    fn round_trip_report() {
        let mut db = Database::open_in_memory().expect("db");
        let id = db.begin_scan("/r").expect("begin");
        assert_eq!(db.get_scan(id).expect("get").status, ScanStatus::Running);
        let report = sample();
        db.finish_scan(id, &report).expect("finish");
        let (row, loaded) = load_report(&db, id).expect("load");
        assert_eq!(row.status, ScanStatus::Completed);
        assert!(row.finished_at_ms.is_some());
        assert_eq!(loaded, report);
    }

    #[test]
    fn finish_twice_is_rejected_and_rolls_back() {
        let mut db = Database::open_in_memory().expect("db");
        let id = db.begin_scan("/r").expect("begin");
        db.finish_scan(id, &sample()).expect("finish");
        assert!(db.finish_scan(id, &sample()).is_err());
        let n: i64 = db
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM scan_entries WHERE session_id = ?1",
                [id],
                |r| r.get(0),
            )
            .expect("count");
        assert_eq!(n, 4, "second finish must not duplicate entries");
    }

    #[test]
    fn interrupted_scans_are_reconciled() {
        let db = Database::open_in_memory().expect("db");
        let a = db.begin_scan("/a").expect("begin");
        let b = db.begin_scan("/b").expect("begin");
        db.fail_scan(b, "boom").expect("fail");
        assert_eq!(db.mark_interrupted_scans().expect("mark"), 1);
        assert_eq!(db.get_scan(a).expect("a").status, ScanStatus::Interrupted);
        let b = db.get_scan(b).expect("b");
        assert_eq!(b.status, ScanStatus::Failed);
        assert_eq!(b.error_message.as_deref(), Some("boom"));
    }

    #[test]
    fn list_is_newest_first_and_limited() {
        let db = Database::open_in_memory().expect("db");
        for i in 0..5 {
            db.begin_scan(&format!("/r{i}")).expect("begin");
        }
        let rows = db.list_scans(3).expect("list");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].root_path, "/r4");
    }

    #[test]
    fn missing_session_is_not_found() {
        let db = Database::open_in_memory().expect("db");
        assert!(matches!(db.get_scan(42), Err(ProhoriError::NotFound(_))));
    }
}
