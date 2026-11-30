//! Bridge-independent orchestration: validation, persistence, cancellation.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use anyhow::{anyhow, Context};
use prohori_core::{
    CancelToken, EntryKind, EntrySummary, IssueKind, ScanIssue, ScanOptions, ScanProgress,
    ScanReport, ScanStatus, ScanTotals,
};
use prohori_database::{Database, ScanSessionRow};
use prohori_filesystem::{validate_scan_root, ScanRoot};

use crate::api::scan::*;

pub const DATABASE_FILE: &str = "prohori.sqlite3";

static ENGINE: RwLock<Option<Arc<Engine>>> = RwLock::new(None);

pub struct Engine {
    db: Mutex<Database>,
    db_path: PathBuf,
    active: Mutex<HashMap<i64, CancelToken>>,
    active_discovery: Mutex<HashMap<i64, CancelToken>>,
    pub(crate) cleanup: crate::cleanup_engine::CleanupState,
}

/// A validated scan with its session row already created.
pub struct PreparedScan {
    pub session_id: i64,
    root: ScanRoot,
    options: ScanOptions,
    cancel: CancelToken,
}

pub fn default_concurrency() -> u32 {
    u32::try_from(ScanOptions::default().concurrency).unwrap_or(1)
}

pub fn init(data_dir: &str) -> anyhow::Result<EngineInfo> {
    let (engine, info) = Engine::open(Path::new(data_dir))?;
    let mut slot = ENGINE
        .write()
        .map_err(|_| anyhow!("engine lock poisoned"))?;
    *slot = Some(Arc::new(engine));
    drop(slot);
    crate::scheduler::start_once();
    Ok(info)
}

pub fn get() -> anyhow::Result<Arc<Engine>> {
    ENGINE
        .read()
        .map_err(|_| anyhow!("engine lock poisoned"))?
        .clone()
        .ok_or_else(|| anyhow!(prohori_core::ProhoriError::NotInitialised))
}

impl Engine {
    pub fn open(data_dir: &Path) -> anyhow::Result<(Self, EngineInfo)> {
        Self::open_with(
            data_dir,
            Arc::new(prohori_platform::process::SystemProcessProbe),
        )
    }

    /// Open with an explicit process probe (tests use a scripted one).
    pub fn open_with(
        data_dir: &Path,
        probe: Arc<dyn prohori_platform::process::ProcessProbe>,
    ) -> anyhow::Result<(Self, EngineInfo)> {
        if !data_dir.is_absolute() {
            return Err(anyhow!("data directory must be absolute"));
        }
        // Owner-only: the database records paths and folder names.
        prohori_quarantine::secure_private_dir(data_dir)
            .with_context(|| format!("creating data directory {}", data_dir.display()))?;
        let db_path = data_dir.join(DATABASE_FILE);
        let db = Database::open(&db_path)?;
        let recovered = db.mark_interrupted_scans()?;
        let recovered_discoveries = db.mark_interrupted_discoveries()?;
        let cleanup = crate::cleanup_engine::CleanupState::open(data_dir, probe);
        let reconciled = cleanup.reconcile(&db)?;
        let info = EngineInfo {
            engine_version: prohori_core::ENGINE_VERSION.to_owned(),
            schema_version: prohori_database::current_version(db.conn())?,
            database_path: db_path.to_string_lossy().into_owned(),
            interrupted_scans_recovered: u32::try_from(recovered).unwrap_or(u32::MAX),
            interrupted_discoveries_recovered: u32::try_from(recovered_discoveries)
                .unwrap_or(u32::MAX),
            allocated_size_supported: prohori_filesystem::ALLOCATED_SIZE_SUPPORTED,
            cleanup_items_reconciled: u32::try_from(reconciled).unwrap_or(u32::MAX),
            quarantine_path: cleanup.store_path(),
        };
        Ok((
            Self {
                db: Mutex::new(db),
                db_path,
                active: Mutex::new(HashMap::new()),
                active_discovery: Mutex::new(HashMap::new()),
                cleanup,
            },
            info,
        ))
    }

    /// Detection context: the given one (tests) or the real environment, always
    /// with the user's current rules from the database.
    pub(crate) fn detect_context(
        &self,
        ctx: Option<prohori_discovery::DetectContext>,
    ) -> anyhow::Result<prohori_discovery::DetectContext> {
        let ctx = match ctx {
            Some(c) => c,
            None => prohori_discovery::DetectContext::current()
                .ok_or_else(|| anyhow!("unsupported operating system"))?,
        };
        Ok(ctx.with_user_rules(self.db()?.list_user_rules()?))
    }

    pub fn database_path(&self) -> &Path {
        &self.db_path
    }

    pub(crate) fn db(&self) -> anyhow::Result<std::sync::MutexGuard<'_, Database>> {
        self.db
            .lock()
            .map_err(|_| anyhow!("database lock poisoned"))
    }

    pub(crate) fn active_discovery(
        &self,
    ) -> anyhow::Result<std::sync::MutexGuard<'_, HashMap<i64, CancelToken>>> {
        self.active_discovery
            .lock()
            .map_err(|_| anyhow!("registry lock poisoned"))
    }

    pub fn prepare_scan(&self, request: &ScanRequest) -> anyhow::Result<PreparedScan> {
        let defaults = ScanOptions::default();
        let options = ScanOptions {
            concurrency: request
                .concurrency
                .map_or(defaults.concurrency, |c| c as usize),
            stay_on_filesystem: request.stay_on_filesystem,
            top_files: request.top_files as usize,
            top_dirs: request.top_dirs as usize,
            max_recorded_issues: defaults.max_recorded_issues,
        };
        options.validate()?;
        let root = validate_scan_root(Path::new(&request.root_path))?;
        let session_id = self.db()?.begin_scan(&root.display())?;
        let cancel = CancelToken::new();
        self.active
            .lock()
            .map_err(|_| anyhow!("registry lock poisoned"))?
            .insert(session_id, cancel.clone());
        Ok(PreparedScan {
            session_id,
            root,
            options,
            cancel,
        })
    }

    /// Run a prepared scan to completion on the current thread.
    ///
    /// `emit` returns `false` when the receiver is gone; the scan is then cancelled.
    pub fn run_prepared(&self, p: PreparedScan, mut emit: impl FnMut(ScanEvent) -> bool) {
        let id = p.session_id;
        let cancel = p.cancel.clone();
        let started_at_ms = prohori_core::now_utc_ms();
        if !emit(event(ScanEventKind::Started, id)) {
            cancel.cancel();
        }
        let result = prohori_scanner::scan(&p.root, &p.options, &p.cancel, |progress| {
            let mut e = event(ScanEventKind::Progress, id);
            e.progress = Some(progress_dto(&progress));
            if !emit(e) {
                cancel.cancel();
            }
        });
        if let Ok(mut active) = self.active.lock() {
            active.remove(&id);
        }
        match result {
            Ok(report) => {
                let warning = self
                    .db()
                    .and_then(|mut db| db.finish_scan(id, &report).map_err(Into::into))
                    .err()
                    .map(|e| format!("report was not saved to history: {e}"));
                let mut e = event(ScanEventKind::Completed, id);
                e.report = Some(report_dto(id, started_at_ms, &report));
                e.persistence_warning = warning;
                emit(e);
            }
            Err(err) => {
                let msg = err.to_string();
                if let Ok(db) = self.db() {
                    let _ = db.fail_scan(id, &msg);
                }
                let mut e = event(ScanEventKind::Failed, id);
                e.error = Some(msg);
                emit(e);
            }
        }
    }

    pub fn cancel(&self, session_id: i64) -> bool {
        self.active
            .lock()
            .ok()
            .and_then(|a| a.get(&session_id).map(CancelToken::cancel))
            .is_some()
    }

    pub fn list_scans(&self, limit: u32) -> anyhow::Result<Vec<ScanSessionDto>> {
        Ok(self
            .db()?
            .list_scans(limit.min(1_000))?
            .iter()
            .map(session_dto)
            .collect())
    }

    pub fn load_scan(&self, session_id: i64) -> anyhow::Result<ScanReportDto> {
        let db = self.db()?;
        let (row, report) = prohori_database::load_report(&db, session_id)?;
        Ok(report_dto(row.id, row.started_at_ms, &report))
    }
}

fn event(kind: ScanEventKind, session_id: i64) -> ScanEvent {
    ScanEvent {
        kind,
        session_id,
        progress: None,
        report: None,
        error: None,
        persistence_warning: None,
    }
}

pub(crate) fn i(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn progress_dto(p: &ScanProgress) -> ScanProgressDto {
    ScanProgressDto {
        files: i(p.files),
        directories: i(p.directories),
        logical_bytes: i(p.logical_bytes),
        issues: i(p.issues),
        current_path: p.current_path.clone(),
        elapsed_ms: i(p.elapsed_ms),
    }
}

fn totals_dto(t: &ScanTotals) -> ScanTotalsDto {
    ScanTotalsDto {
        files: i(t.files),
        directories: i(t.directories),
        symlinks: i(t.symlinks),
        other_entries: i(t.other_entries),
        logical_bytes: i(t.logical_bytes),
        allocated_bytes: t.allocated_bytes.map(i),
        hardlink_duplicates: i(t.hardlink_duplicates),
        issues: i(t.issues),
    }
}

pub(crate) fn status_dto(s: ScanStatus) -> ScanStatusDto {
    match s {
        ScanStatus::Running => ScanStatusDto::Running,
        ScanStatus::Completed => ScanStatusDto::Completed,
        ScanStatus::Cancelled => ScanStatusDto::Cancelled,
        ScanStatus::Failed => ScanStatusDto::Failed,
        ScanStatus::Interrupted => ScanStatusDto::Interrupted,
    }
}

pub(crate) fn entry_kind_dto(k: EntryKind) -> EntryKindDto {
    match k {
        EntryKind::File => EntryKindDto::File,
        EntryKind::Directory => EntryKindDto::Directory,
        EntryKind::Symlink => EntryKindDto::Symlink,
        EntryKind::Other => EntryKindDto::Other,
    }
}

fn entry_dto(e: &EntrySummary) -> EntrySummaryDto {
    EntrySummaryDto {
        path: e.path.clone(),
        kind: entry_kind_dto(e.kind),
        logical_bytes: i(e.logical_bytes),
        allocated_bytes: e.allocated_bytes.map(i),
        file_count: i(e.file_count),
        complete: e.complete,
    }
}

fn issue_dto(x: &ScanIssue) -> ScanIssueDto {
    ScanIssueDto {
        kind: match x.kind {
            IssueKind::PermissionDenied => IssueKindDto::PermissionDenied,
            IssueKind::Vanished => IssueKindDto::Vanished,
            IssueKind::MountBoundarySkipped => IssueKindDto::MountBoundarySkipped,
            IssueKind::ReparsePointSkipped => IssueKindDto::ReparsePointSkipped,
            IssueKind::Io => IssueKindDto::Io,
        },
        path: x.path.clone(),
        message: x.message.clone(),
    }
}

fn report_dto(session_id: i64, started_at_ms: i64, r: &ScanReport) -> ScanReportDto {
    ScanReportDto {
        session_id,
        root: r.root.clone(),
        status: status_dto(r.status),
        started_at_ms,
        duration_ms: i(r.duration_ms),
        totals: totals_dto(&r.totals),
        root_children: r.root_children.iter().map(entry_dto).collect(),
        top_files: r.top_files.iter().map(entry_dto).collect(),
        top_dirs: r.top_dirs.iter().map(entry_dto).collect(),
        issues: r.issues.iter().map(issue_dto).collect(),
    }
}

fn session_dto(s: &ScanSessionRow) -> ScanSessionDto {
    ScanSessionDto {
        id: s.id,
        root_path: s.root_path.clone(),
        status: status_dto(s.status),
        started_at_ms: s.started_at_ms,
        finished_at_ms: s.finished_at_ms,
        duration_ms: s.duration_ms,
        totals: totals_dto(&s.totals),
        error_message: s.error_message.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(root: &Path) -> ScanRequest {
        ScanRequest {
            root_path: root.to_string_lossy().into_owned(),
            concurrency: Some(2),
            stay_on_filesystem: true,
            top_files: 10,
            top_dirs: 10,
        }
    }

    #[test]
    fn scan_is_streamed_persisted_and_reloadable() {
        let data = tempfile::tempdir().expect("tempdir");
        let target = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir(target.path().join("sub")).expect("mkdir");
        std::fs::write(target.path().join("sub/a.bin"), vec![0u8; 321]).expect("write");

        let (engine, info) = Engine::open(data.path()).expect("open");
        assert_eq!(info.schema_version, prohori_database::LATEST_VERSION);
        let p = engine
            .prepare_scan(&request(target.path()))
            .expect("prepare");
        let id = p.session_id;
        let mut events = Vec::new();
        engine.run_prepared(p, |e| {
            events.push(e);
            true
        });
        assert_eq!(events.first().map(|e| e.kind), Some(ScanEventKind::Started));
        let last = events.last().expect("events");
        assert_eq!(last.kind, ScanEventKind::Completed);
        assert!(last.persistence_warning.is_none());
        let report = last.report.clone().expect("report");
        assert_eq!(report.totals.logical_bytes, 321);
        assert_eq!(report.status, ScanStatusDto::Completed);

        let loaded = engine.load_scan(id).expect("load");
        assert_eq!(loaded.totals, report.totals);
        assert_eq!(loaded.top_files, report.top_files);
        let history = engine.list_scans(10).expect("list");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].status, ScanStatusDto::Completed);
        assert!(!engine.cancel(id), "finished scan is no longer cancellable");
    }

    #[test]
    fn invalid_root_fails_before_any_session_is_created() {
        let data = tempfile::tempdir().expect("tempdir");
        let (engine, _) = Engine::open(data.path()).expect("open");
        let missing = data.path().join("missing");
        assert!(engine.prepare_scan(&request(&missing)).is_err());
        let mut rel = request(data.path());
        rel.root_path = "relative/path".into();
        assert!(engine.prepare_scan(&rel).is_err());
        assert!(engine.list_scans(10).expect("list").is_empty());
    }

    #[test]
    fn dropped_receiver_cancels_scan() {
        let data = tempfile::tempdir().expect("tempdir");
        let target = tempfile::tempdir().expect("tempdir");
        for d in 0..4 {
            std::fs::create_dir(target.path().join(format!("d{d}"))).expect("mkdir");
        }
        let (engine, _) = Engine::open(data.path()).expect("open");
        let p = engine
            .prepare_scan(&request(target.path()))
            .expect("prepare");
        let id = p.session_id;
        engine.run_prepared(p, |_| false);
        let s = engine.list_scans(1).expect("list");
        assert_eq!(s[0].id, id);
        assert_eq!(s[0].status, ScanStatusDto::Cancelled);
    }

    #[test]
    fn reopening_marks_running_scans_interrupted() {
        let data = tempfile::tempdir().expect("tempdir");
        let target = tempfile::tempdir().expect("tempdir");
        let (engine, _) = Engine::open(data.path()).expect("open");
        let p = engine
            .prepare_scan(&request(target.path()))
            .expect("prepare");
        let id = p.session_id;
        drop(p); // simulate the process dying mid-scan
        drop(engine);
        let (engine, info) = Engine::open(data.path()).expect("reopen");
        assert_eq!(info.interrupted_scans_recovered, 1);
        let s = engine.list_scans(1).expect("list");
        assert_eq!((s[0].id, s[0].status), (id, ScanStatusDto::Interrupted));
    }
}
