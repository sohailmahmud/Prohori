//! Filesystem behaviour tests. Every test builds a synthetic fixture inside a
//! fresh temporary directory; nothing touches real user data.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use prohori_core::{CancelToken, IssueKind, ScanOptions, ScanReport, ScanStatus};
use prohori_filesystem::validate_scan_root;

fn write(path: &Path, len: usize) {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).expect("mkdir");
    }
    fs::write(path, vec![7u8; len]).expect("write");
}

fn opts(concurrency: usize) -> ScanOptions {
    ScanOptions {
        concurrency,
        top_files: 10,
        top_dirs: 10,
        ..ScanOptions::default()
    }
}

fn run(dir: &Path, o: &ScanOptions) -> ScanReport {
    let root = validate_scan_root(dir).expect("root");
    prohori_scanner::scan(&root, o, &CancelToken::new(), |_| {}).expect("scan")
}

/// root/
///   top.bin            100
///   a/one.bin           10
///   a/b/two.bin       2000
///   a/b/c/three.bin    300
///   d/four.bin          40
///   empty/
fn fixture() -> tempfile::TempDir {
    let t = tempfile::tempdir().expect("tempdir");
    let r = t.path();
    write(&r.join("top.bin"), 100);
    write(&r.join("a/one.bin"), 10);
    write(&r.join("a/b/two.bin"), 2000);
    write(&r.join("a/b/c/three.bin"), 300);
    write(&r.join("d/four.bin"), 40);
    fs::create_dir(r.join("empty")).expect("mkdir");
    t
}

/// `base` joined with path components, using the platform's separator.
fn under(base: &str, parts: &[&str]) -> String {
    let mut p = std::path::PathBuf::from(base);
    for part in parts {
        p.push(part);
    }
    p.to_string_lossy().into_owned()
}

fn canon(p: &Path) -> String {
    fs::canonicalize(p)
        .expect("canon")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn empty_directory() {
    let t = tempfile::tempdir().expect("tempdir");
    let r = run(t.path(), &opts(2));
    assert_eq!(r.status, ScanStatus::Completed);
    assert_eq!(r.totals.files, 0);
    assert_eq!(r.totals.logical_bytes, 0);
    assert!(r.root_children.is_empty());
    assert!(r.top_files.is_empty());
}

#[test]
fn totals_and_rankings_are_exact() {
    let t = fixture();
    let r = run(t.path(), &opts(3));
    assert_eq!(r.status, ScanStatus::Completed);
    assert_eq!(r.totals.files, 5);
    assert_eq!(r.totals.directories, 5); // a, a/b, a/b/c, d, empty
    assert_eq!(r.totals.logical_bytes, 2450);
    assert_eq!(r.totals.issues, 0);

    let files: Vec<u64> = r.top_files.iter().map(|f| f.logical_bytes).collect();
    assert_eq!(files, [2000, 300, 100, 40, 10]);

    let children: BTreeMap<String, u64> = r
        .root_children
        .iter()
        .map(|c| (c.path.clone(), c.logical_bytes))
        .collect();
    let base = canon(t.path());
    assert_eq!(children[&under(&base, &["a"])], 2310);
    assert_eq!(children[&under(&base, &["d"])], 40);
    assert_eq!(children[&under(&base, &["empty"])], 0);
    // Root children plus root-level files equal the total.
    assert_eq!(children.values().sum::<u64>() + 100, r.totals.logical_bytes);

    let dirs: Vec<(String, u64)> = r
        .top_dirs
        .iter()
        .map(|d| (d.path.clone(), d.logical_bytes))
        .collect();
    assert_eq!(dirs[0], (under(&base, &["a"]), 2310));
    assert_eq!(dirs[1], (under(&base, &["a", "b"]), 2300));
    assert_eq!(dirs[2], (under(&base, &["a", "b", "c"]), 300));
    assert!(r.top_dirs.iter().all(|d| d.complete));
}

#[test]
fn concurrency_does_not_change_results() {
    let t = fixture();
    let a = run(t.path(), &opts(1));
    let b = run(t.path(), &opts(8));
    assert_eq!(a.totals, b.totals);
    assert_eq!(a.top_files, b.top_files);
    assert_eq!(a.top_dirs, b.top_dirs);
    assert_eq!(a.root_children, b.root_children);
}

#[test]
fn top_n_limits_are_respected() {
    let t = tempfile::tempdir().expect("tempdir");
    for i in 0..50 {
        write(&t.path().join(format!("d{i}/f.bin")), i + 1);
    }
    let o = ScanOptions {
        top_files: 3,
        top_dirs: 4,
        ..opts(4)
    };
    let r = run(t.path(), &o);
    assert_eq!(r.top_files.len(), 3);
    assert_eq!(r.top_dirs.len(), 4);
    assert_eq!(r.top_files[0].logical_bytes, 50);
    assert_eq!(r.totals.files, 50);
}

#[test]
fn unicode_and_deep_paths() {
    let t = tempfile::tempdir().expect("tempdir");
    write(&t.path().join("প্রহরী/日本語/emoji 🚀.txt"), 42);
    // 200 levels with one-letter names: deep, but within macOS's 1,024-byte
    // PATH_MAX (Linux allows 4,096; Rust's std uses long paths on Windows).
    let mut deep = t.path().join("deep");
    for _ in 0..200 {
        deep.push("d");
    }
    write(&deep.join("leaf.bin"), 8);
    let r = run(t.path(), &opts(2));
    assert_eq!(r.status, ScanStatus::Completed);
    assert_eq!(r.totals.files, 2);
    assert_eq!(r.totals.logical_bytes, 50);
    assert!(r.top_files.iter().any(|f| f.path.ends_with("emoji 🚀.txt")));
}

#[test]
fn large_and_empty_files() {
    let t = tempfile::tempdir().expect("tempdir");
    write(&t.path().join("empty.bin"), 0);
    // Sparse 4 GiB file: logical size is large, allocated is small.
    let big = t.path().join("sparse.bin");
    let f = fs::File::create(&big).expect("create");
    f.set_len(4 << 30).expect("set_len");
    drop(f);
    let r = run(t.path(), &opts(1));
    assert_eq!(r.totals.files, 2);
    assert_eq!(r.totals.logical_bytes, 4 << 30);
    #[cfg(unix)]
    assert!(r.totals.allocated_bytes.expect("unix reports allocated") < 1 << 20);
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn symlinks_are_counted_not_followed() {
        let outside = tempfile::tempdir().expect("tempdir");
        write(&outside.path().join("huge.bin"), 50_000);
        let t = tempfile::tempdir().expect("tempdir");
        write(&t.path().join("real.bin"), 10);
        symlink(outside.path(), t.path().join("link_to_outside")).expect("symlink");
        symlink(t.path().join("nope"), t.path().join("broken")).expect("symlink");
        fs::create_dir(t.path().join("loop")).expect("mkdir");
        symlink(t.path(), t.path().join("loop/back_to_root")).expect("symlink");

        let r = run(t.path(), &opts(2));
        assert_eq!(r.status, ScanStatus::Completed);
        assert_eq!(r.totals.files, 1);
        assert_eq!(r.totals.symlinks, 3);
        // Only link sizes (the target path length), never the 50 KB outside file.
        assert!(r.totals.logical_bytes < 1_000, "{}", r.totals.logical_bytes);
        assert!(r.top_files.iter().all(|f| !f.path.contains("huge")));
    }

    #[test]
    fn hard_links_counted_once() {
        let t = tempfile::tempdir().expect("tempdir");
        write(&t.path().join("a/orig.bin"), 1000);
        fs::hard_link(t.path().join("a/orig.bin"), t.path().join("b_link.bin")).expect("link");
        let r = run(t.path(), &opts(2));
        assert_eq!(r.totals.files, 1);
        assert_eq!(r.totals.hardlink_duplicates, 1);
        assert_eq!(r.totals.logical_bytes, 1000);
    }

    #[test]
    fn fifo_is_other_entry() {
        let t = tempfile::tempdir().expect("tempdir");
        let fifo = t.path().join("pipe");
        let ok = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            return; // mkfifo unavailable
        }
        let r = run(t.path(), &opts(1));
        assert_eq!(r.totals.other_entries, 1);
        assert_eq!(r.totals.files, 0);
    }

    fn is_root_user() -> bool {
        use std::os::unix::fs::MetadataExt;
        fs::metadata("/proc/self")
            .map(|m| m.uid() == 0)
            .unwrap_or(false)
    }

    #[test]
    fn permission_denied_is_reported_and_scan_continues() {
        if is_root_user() {
            eprintln!("skipped: root bypasses permission bits (run as a normal user)");
            return;
        }
        let t = tempfile::tempdir().expect("tempdir");
        write(&t.path().join("ok/x.bin"), 5);
        write(&t.path().join("locked/inner/y.bin"), 5);
        let locked = t.path().join("locked/inner");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");
        let r = run(t.path(), &opts(2));
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("chmod");

        assert_eq!(r.status, ScanStatus::Completed);
        assert_eq!(r.totals.files, 1);
        assert_eq!(r.totals.issues, 1);
        assert_eq!(r.issues[0].kind, IssueKind::PermissionDenied);
        let locked_child = r
            .root_children
            .iter()
            .find(|c| c.path.ends_with("/locked"))
            .expect("locked child");
        assert!(!locked_child.complete);
        let ok_child = r
            .root_children
            .iter()
            .find(|c| c.path.ends_with("/ok"))
            .expect("ok child");
        assert!(ok_child.complete);
    }

    #[test]
    fn read_only_files_are_measured() {
        let t = tempfile::tempdir().expect("tempdir");
        let f = t.path().join("ro.bin");
        write(&f, 77);
        fs::set_permissions(&f, fs::Permissions::from_mode(0o444)).expect("chmod");
        let r = run(t.path(), &opts(1));
        assert_eq!(r.totals.logical_bytes, 77);
    }
}

#[test]
fn cancel_before_start_returns_cancelled_partial_report() {
    let t = fixture();
    let root = validate_scan_root(t.path()).expect("root");
    let cancel = CancelToken::new();
    cancel.cancel();
    let r = prohori_scanner::scan(&root, &opts(2), &cancel, |_| {}).expect("scan");
    assert_eq!(r.status, ScanStatus::Cancelled);
    assert!(r.totals.files < 5);
}

#[test]
fn cancel_during_scan_stops_promptly() {
    let t = tempfile::tempdir().expect("tempdir");
    for d in 0..40 {
        for f in 0..250 {
            write(&t.path().join(format!("d{d:02}/s/f{f}.bin")), 1);
        }
    }
    let root = validate_scan_root(t.path()).expect("root");
    let cancel = CancelToken::new();
    let c2 = cancel.clone();
    let mut calls = 0;
    let started = std::time::Instant::now();
    let r = prohori_scanner::scan(&root, &opts(1), &cancel, |_| {
        calls += 1;
        c2.cancel();
    })
    .expect("scan");
    // Either all work finished before the first progress tick (then the late cancel
    // must not mislabel the report), or the cancel cut the scan short.
    match r.status {
        ScanStatus::Completed => assert_eq!(r.totals.files, 10_000),
        ScanStatus::Cancelled => {
            assert!(r.totals.files < 10_000);
            assert!(r.root_children.iter().any(|c| !c.complete) || r.root_children.len() < 40);
        }
        other => panic!("unexpected status {other:?}"),
    }
    assert!(calls >= 1);
    assert!(started.elapsed().as_secs() < 30);
}

#[test]
fn cancel_after_completion_reports_completed() {
    let t = fixture();
    let root = validate_scan_root(t.path()).expect("root");
    let cancel = CancelToken::new();
    let c2 = cancel.clone();
    // The final progress callback happens after all work; cancelling there is too late.
    let r = prohori_scanner::scan(&root, &opts(1), &cancel, |p| {
        if p.files == 5 {
            c2.cancel();
        }
    })
    .expect("scan");
    assert_eq!(r.status, ScanStatus::Completed);
    assert_eq!(r.totals.files, 5);
}

#[test]
fn progress_is_reported_and_final_matches_totals() {
    let t = fixture();
    let root = validate_scan_root(t.path()).expect("root");
    let mut last = None;
    let r = prohori_scanner::scan(&root, &opts(2), &CancelToken::new(), |p| last = Some(p))
        .expect("scan");
    let last = last.expect("at least one progress event");
    assert_eq!(last.files, r.totals.files);
    assert_eq!(last.logical_bytes, r.totals.logical_bytes);
}

#[test]
fn invalid_options_are_rejected() {
    let t = fixture();
    let root = validate_scan_root(t.path()).expect("root");
    let o = ScanOptions {
        concurrency: 0,
        ..ScanOptions::default()
    };
    assert!(prohori_scanner::scan(&root, &o, &CancelToken::new(), |_| {}).is_err());
}

/// The scan must not change anything in the tree: names, sizes, mtimes, contents.
#[test]
fn scan_does_not_modify_the_tree() {
    let t = fixture();
    let before = snapshot(t.path());
    let _ = run(t.path(), &opts(4));
    let after = snapshot(t.path());
    assert_eq!(before, after);
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, (u64, SystemTime, Vec<u8>)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).expect("read_dir") {
            let e = e.expect("entry");
            // Not `DirEntry::metadata`: on Windows that returns the copy of a
            // folder's timestamps cached in its parent's listing, which NTFS
            // updates lazily, so a stale value could look like a change.
            let md = fs::symlink_metadata(e.path()).expect("meta");
            let content = if md.is_file() {
                fs::read(e.path()).expect("read")
            } else {
                Vec::new()
            };
            out.insert(e.path(), (md.len(), md.modified().expect("mtime"), content));
            if md.is_dir() {
                stack.push(e.path());
            }
        }
    }
    out
}

/// Files appearing and disappearing during a scan must never fail or hang it.
#[test]
fn concurrent_churn_is_tolerated() {
    let t = tempfile::tempdir().expect("tempdir");
    for d in 0..8 {
        for f in 0..50 {
            write(&t.path().join(format!("d{d}/f{f}")), 3);
        }
    }
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let churn_root = t.path().to_path_buf();
    let s2 = stop.clone();
    let churn = std::thread::spawn(move || {
        let mut i = 0u64;
        while !s2.load(std::sync::atomic::Ordering::Relaxed) {
            let d = churn_root.join(format!("d{}", i % 8));
            let p = d.join(format!("f{}", i % 50));
            let _ = fs::remove_file(&p);
            let _ = fs::write(&p, b"abc");
            if i.is_multiple_of(97) {
                let sub = d.join("tmp_sub");
                let _ = fs::create_dir(&sub);
                let _ = fs::remove_dir(&sub);
            }
            i += 1;
        }
    });
    for _ in 0..5 {
        let r = run(t.path(), &opts(4));
        assert_eq!(r.status, ScanStatus::Completed);
        assert!(r.issues.iter().all(|i| i.kind == IssueKind::Vanished));
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    churn.join().expect("churn thread");
}
