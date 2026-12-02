//! Engine-level cleanup tests: real moves inside temp dirs, scripted process probe.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use prohori_database::{CleanupItemState as S, Database};
use prohori_platform::process::{FixedProcessProbe, ProcessCheck};
use prohori_platform::{Environment, TargetOs};

use super::*;
use crate::engine::{Engine, DATABASE_FILE};

struct Fx {
    _t: tempfile::TempDir,
    home: PathBuf,
    data: PathBuf,
}

impl Fx {
    fn ctx(&self) -> DetectContext {
        DetectContext::new(
            Environment::new(TargetOs::Linux).with_var("HOME", self.home.as_os_str()),
        )
    }
    fn engine(&self, check: ProcessCheck) -> Engine {
        Engine::open_with(&self.data, Arc::new(FixedProcessProbe(check)))
            .expect("open")
            .0
    }
    fn idle(&self) -> Engine {
        self.engine(ProcessCheck::NotRunning)
    }
    fn write(&self, rel: &str, n: usize) {
        let p = self.home.join(rel);
        fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        fs::write(p, vec![7u8; n]).expect("write");
    }
}

fn fx() -> Fx {
    let t = tempfile::tempdir().expect("tempdir");
    let base = fs::canonicalize(t.path()).expect("canon");
    let f = Fx {
        home: base.join("home"),
        data: base.join("data"),
        _t: t,
    };
    f.write(".claude/cache/changelog.md", 300);
    f.write(".claude/debug/session.txt", 700);
    f.write(".claude/projects/p/s.jsonl", 5000);
    f.write(".claude/settings.json", 20);
    f
}

fn cid(p: &CleanupPreviewDto, name: &str) -> u32 {
    p.candidates
        .iter()
        .find(|c| c.path.ends_with(&format!("/{name}")))
        .unwrap_or_else(|| panic!("{name}"))
        .id
}

fn approval(p: &CleanupPreviewDto, items: &[u32], ack: &[u32]) -> CleanupApprovalDto {
    CleanupApprovalDto {
        preview_id: p.preview_id,
        item_ids: items.to_vec(),
        acknowledged_ids: ack.to_vec(),
        understands_quarantine_is_not_backup: true,
    }
}

fn run(e: &Engine, job: CleanupJob) -> Vec<CleanupEvent> {
    let mut v = Vec::new();
    e.run_cleanup(job, |ev| {
        v.push(ev);
        true
    });
    v
}

#[test]
fn approve_move_restore_and_purge() {
    let f = fx();
    let e = f.idle();
    let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
    assert!(p.quarantine_available);
    assert!(p
        .candidates
        .iter()
        .all(|c| !c.path.contains("projects") && !c.path.ends_with("settings.json")));
    let (cache, debug) = (cid(&p, "cache"), cid(&p, "debug"));

    let job = e
        .approve_cleanup(&approval(&p, &[cache, debug], &[debug]))
        .expect("approve");
    let events = run(&e, job);
    let done = events.last().expect("events");
    assert_eq!(done.kind, CleanupEventKind::Completed);
    assert_eq!(
        done.operation_state,
        Some(CleanupOperationStateDto::Completed)
    );
    assert_eq!((done.quarantined_count, done.quarantined_bytes), (2, 1000));
    assert!(!f.home.join(".claude/cache").exists() && !f.home.join(".claude/debug").exists());
    assert!(
        f.home.join(".claude/projects/p/s.jsonl").exists(),
        "protected data untouched"
    );

    let q = e.list_quarantine().expect("list");
    assert_eq!(q.len(), 2);
    let qid = |name: &str| {
        q.iter()
            .find(|x| x.original_path.ends_with(name))
            .expect("q")
            .id
    };

    // Restore to the original location.
    let r = e
        .restore_quarantined(&[qid("/cache")], RestoreConflictPolicyDto::Skip)
        .expect("restore");
    assert!(r[0].success, "{}", r[0].message);
    assert_eq!(
        fs::read(f.home.join(".claude/cache/changelog.md"))
            .expect("read")
            .len(),
        300
    );

    // Original location re-created by the tool: never overwritten.
    f.write(".claude/debug/new.txt", 3);
    let r = e
        .restore_quarantined(&[qid("/debug")], RestoreConflictPolicyDto::Skip)
        .expect("restore");
    assert!(
        !r[0].success && r[0].state == CleanupItemStateDto::Quarantined,
        "{}",
        r[0].message
    );
    assert_eq!(
        fs::read(f.home.join(".claude/debug/new.txt"))
            .expect("read")
            .len(),
        3
    );

    // Permanent deletion requires the exact confirmation.
    assert!(e.purge_quarantined(&[qid("/debug")], "delete").is_err());
    let r = e
        .purge_quarantined(&[qid("/debug")], PURGE_CONFIRMATION)
        .expect("purge");
    assert!(r[0].success);
    assert!(e.list_quarantine().expect("list").is_empty());
    assert_eq!(
        fs::read_dir(f.data.join("quarantine")).expect("rd").count(),
        0,
        "no slots left behind"
    );
}

#[test]
fn restore_alongside_when_occupied() {
    let f = fx();
    let e = f.idle();
    let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
    let job = e
        .approve_cleanup(&approval(&p, &[cid(&p, "cache")], &[]))
        .expect("approve");
    run(&e, job);
    f.write(".claude/cache/changelog.md", 1);
    let id = e.list_quarantine().expect("list")[0].id;
    let r = e
        .restore_quarantined(&[id], RestoreConflictPolicyDto::RestoreAlongside)
        .expect("restore");
    assert!(r[0].success);
    let path = PathBuf::from(r[0].path.clone().expect("path"));
    assert!(path
        .file_name()
        .expect("name")
        .to_string_lossy()
        .starts_with("cache.prohori-restored-"));
    assert_eq!(
        fs::read(path.join("changelog.md")).expect("read").len(),
        300
    );
    assert_eq!(
        fs::read(f.home.join(".claude/cache/changelog.md"))
            .expect("read")
            .len(),
        1
    );
}

#[test]
fn approvals_are_one_shot_and_strict() {
    let f = fx();
    let e = f.idle();
    let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
    let debug = cid(&p, "debug");
    assert!(
        e.approve_cleanup(&approval(&p, &[debug], &[])).is_err(),
        "review item needs acknowledgement"
    );
    let mut a = approval(&p, &[cid(&p, "cache")], &[]);
    a.understands_quarantine_is_not_backup = false;
    assert!(e.approve_cleanup(&a).is_err());
    let job = e
        .approve_cleanup(&approval(&p, &[cid(&p, "cache")], &[]))
        .expect("first approval");
    assert!(
        e.approve_cleanup(&approval(&p, &[cid(&p, "cache")], &[]))
            .is_err(),
        "preview consumed"
    );
    run(&e, job);
    let mut bogus = approval(&p, &[1], &[]);
    bogus.preview_id = 12345;
    assert!(e.approve_cleanup(&bogus).is_err());
}

#[test]
fn running_tool_blocks_approval() {
    let f = fx();
    let e = f.engine(ProcessCheck::Running(vec!["claude (pid 1)".into()]));
    let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
    let c = p
        .candidates
        .iter()
        .find(|c| c.path.ends_with("/cache"))
        .expect("cache");
    assert!(c.blockers.iter().any(|b| b.contains("running")));
    assert!(!c.selected_by_default);
    assert!(e.approve_cleanup(&approval(&p, &[c.id], &[])).is_err());
    assert!(f.home.join(".claude/cache").exists());
}

#[test]
fn change_after_approval_is_caught_before_moving() {
    let f = fx();
    let e = f.idle();
    let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
    let job = e
        .approve_cleanup(&approval(&p, &[cid(&p, "cache")], &[]))
        .expect("approve");
    f.write(".claude/cache/changelog.md", 301); // stale preview must not authorise this
    let events = run(&e, job);
    let item = events
        .iter()
        .find(|e| e.kind == CleanupEventKind::ItemFinished)
        .expect("item");
    assert_eq!(item.item_state, Some(CleanupItemStateDto::Skipped));
    assert!(item
        .detail
        .as_deref()
        .unwrap_or_default()
        .contains("changed"));
    assert_eq!(
        events.last().expect("done").operation_state,
        Some(CleanupOperationStateDto::Failed)
    );
    assert_eq!(
        fs::read(f.home.join(".claude/cache/changelog.md"))
            .expect("read")
            .len(),
        301
    );
}

#[test]
fn cancel_skips_remaining_items() {
    let f = fx();
    let e = f.idle();
    let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
    let (cache, debug) = (cid(&p, "cache"), cid(&p, "debug"));
    let job = e
        .approve_cleanup(&approval(&p, &[cache, debug], &[debug]))
        .expect("approve");
    job.cancel.cancel();
    let events = run(&e, job);
    assert_eq!(
        events.last().expect("done").operation_state,
        Some(CleanupOperationStateDto::Cancelled)
    );
    assert!(f.home.join(".claude/cache").exists() && f.home.join(".claude/debug").exists());
}

#[test]
fn restart_reconciles_every_interrupted_state() {
    let f = fx();
    let (moved_item, unmoved_item, pending_item, op);
    {
        let e = f.idle();
        let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
        let (cache, debug) = (cid(&p, "cache"), cid(&p, "debug"));
        let job = e
            .approve_cleanup(&approval(&p, &[cache, debug], &[debug]))
            .expect("approve");
        op = job.operation_id;
        let store = e.cleanup.store().expect("store");
        let (c0, i0) = &job.items[0];
        let fp0 = c0.fingerprint.expect("fp");
        let slot0 = store.slot_for(op, *i0);
        let db = e.db().expect("db");
        // Item 0: crash right after the move, before "verifying" was journaled.
        db.set_item_executing(*i0, &slot0.dir.to_string_lossy())
            .expect("exec");
        store
            .move_in(&c0.resource.path, &fp0.identity, &fp0.parent, &slot0)
            .expect("move");
        // Item 1: crash after journaling "executing", before the move.
        let (_, i1) = &job.items[1];
        db.set_item_executing(*i1, &store.slot_for(op, *i1).dir.to_string_lossy())
            .expect("exec");
        moved_item = *i0;
        unmoved_item = *i1;
        drop(db);
        // A second operation, approved but never started.
        let p2 = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
        e.cleanup
            .busy
            .store(false, std::sync::atomic::Ordering::SeqCst);
        let job2 = e
            .approve_cleanup(&approval(&p2, &[cid(&p2, "debug")], &[cid(&p2, "debug")]))
            .expect("approve");
        pending_item = job2.items[0].1;
    }
    let (e, info) = Engine::open_with(
        &f.data,
        Arc::new(FixedProcessProbe(ProcessCheck::NotRunning)),
    )
    .expect("reopen");
    assert_eq!(info.cleanup_items_reconciled, 3);
    let db = e.db().expect("db");
    assert_eq!(
        db.cleanup_item(moved_item).expect("row").state,
        S::Quarantined
    );
    assert_eq!(
        db.cleanup_item(unmoved_item).expect("row").state,
        S::Skipped
    );
    assert_eq!(
        db.cleanup_item(pending_item).expect("row").state,
        S::Skipped
    );
    assert!(f.home.join(".claude/debug/session.txt").exists());
    assert!(db.unfinished_operations().expect("ops").is_empty());
    drop(db);
    assert_eq!(e.list_quarantine().expect("list").len(), 1);
    let _ = op;
}

#[test]
fn interrupted_purge_and_restore_are_reconciled() {
    let f = fx();
    let item;
    {
        let e = f.idle();
        let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
        let job = e
            .approve_cleanup(&approval(&p, &[cid(&p, "cache")], &[]))
            .expect("approve");
        run(&e, job);
        item = e.list_quarantine().expect("list")[0].id;
        // Simulate: purge journaled, then the payload deleted, then a crash.
        let row = e.db().expect("db").cleanup_item(item).expect("row");
        e.db()
            .expect("db")
            .set_item_state(item, S::Purging, None)
            .expect("purging");
        fs::remove_dir_all(PathBuf::from(row.quarantine_slot.expect("slot")).join("payload"))
            .expect("rm");
    }
    let (e, _) = Engine::open_with(
        &f.data,
        Arc::new(FixedProcessProbe(ProcessCheck::NotRunning)),
    )
    .expect("reopen");
    assert_eq!(
        e.db().expect("db").cleanup_item(item).expect("row").state,
        S::Purged
    );

    // Restore journaled and completed on disk, then a crash.
    let f2 = fx();
    let item2;
    {
        let e = f2.idle();
        let p = e.prepare_cleanup_preview(Some(f2.ctx())).expect("preview");
        let job = e
            .approve_cleanup(&approval(&p, &[cid(&p, "cache")], &[]))
            .expect("approve");
        run(&e, job);
        item2 = e.list_quarantine().expect("list")[0].id;
        let row = e.db().expect("db").cleanup_item(item2).expect("row");
        e.db()
            .expect("db")
            .set_item_restoring(item2, &row.original_path)
            .expect("restoring");
        let slot = PathBuf::from(row.quarantine_slot.expect("slot"));
        fs::rename(slot.join("payload"), &row.original_path).expect("manual restore");
    }
    let (e, _) = Engine::open_with(
        &f2.data,
        Arc::new(FixedProcessProbe(ProcessCheck::NotRunning)),
    )
    .expect("reopen");
    assert_eq!(
        e.db().expect("db").cleanup_item(item2).expect("row").state,
        S::Restored
    );
}

#[test]
fn journal_lives_in_the_engine_database() {
    let f = fx();
    let e = f.idle();
    let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
    let job = e
        .approve_cleanup(&approval(&p, &[cid(&p, "cache")], &[]))
        .expect("approve");
    run(&e, job);
    drop(e);
    let db = Database::open(&f.data.join(DATABASE_FILE)).expect("db");
    assert_eq!(db.cleanup_items_in(&[S::Quarantined]).expect("q").len(), 1);
}

#[test]
fn an_approved_job_that_never_runs_releases_the_lock() {
    let f = fx();
    let e = f.idle();
    let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
    let job = e
        .approve_cleanup(&approval(&p, &[cid(&p, "cache")], &[]))
        .expect("approve");
    let busy = e
        .restore_quarantined(&[1], RestoreConflictPolicyDto::Skip)
        .expect_err("locked while approved");
    assert!(busy.to_string().contains("already running"), "{busy}");
    drop(job); // e.g. its worker thread could not be started
    let p = e.prepare_cleanup_preview(Some(f.ctx())).expect("preview");
    let job = e
        .approve_cleanup(&approval(&p, &[cid(&p, "cache")], &[]))
        .expect("lock was released");
    run(&e, job);
    assert!(
        e.restore_quarantined(&[], RestoreConflictPolicyDto::Skip)
            .is_ok(),
        "released after running"
    );
}

#[cfg(unix)]
#[test]
fn data_directory_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let f = fx();
    let _e = f.idle();
    let mode = fs::metadata(&f.data).expect("meta").permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
}
