//! Read-only filesystem scanner.
//!
//! # Safety contract
//! The scanner only lists directories and reads metadata. It never opens file
//! contents, never writes, renames, moves or deletes, and never follows symbolic
//! links, Windows reparse points or (by default) mount boundaries. A test in
//! this crate fails the build if mutating filesystem APIs appear in its source.
//!
//! # Memory
//! Traversal is an iterative depth-first walk. Live memory is bounded by the
//! pending sibling directory names along the current path of each worker, plus
//! fixed-size top-N lists and a capped issue list. No full inventory is kept.
//!
//! # Concurrency
//! The root's immediate subdirectories are distributed over a bounded pool of
//! worker threads (`ScanOptions::concurrency`). Each worker walks one subtree at
//! a time. Balance is coarse when one subtree dominates; see the architecture docs.

mod walk;

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use prohori_analyzer::{Accumulator, TopN};
use prohori_core::{CancelToken, ScanOptions, ScanProgress, ScanReport, ScanStatus, ScanTotals};
use prohori_filesystem::{ALLOCATED_SIZE_SUPPORTED, ScanRoot};

use walk::{Shared, Walker};

/// How often progress snapshots are emitted.
pub const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// Scan `root` read-only and return a measured report.
///
/// `on_progress` is invoked on the calling thread roughly every
/// [`PROGRESS_INTERVAL`] and once at the end. If `cancel` fires, workers stop at
/// the next entry and a report with [`ScanStatus::Cancelled`] and partial totals
/// is returned. A cancel that arrives after all work finished yields `Completed`.
pub fn scan(
    root: &ScanRoot,
    opts: &ScanOptions,
    cancel: &CancelToken,
    mut on_progress: impl FnMut(ScanProgress),
) -> prohori_core::Result<ScanReport> {
    opts.validate()?;
    let started = Instant::now();
    let shared = Shared::new(root, opts, cancel);

    // The root itself is listed on this thread; its subdirectories become work units.
    let mut root_acc = Accumulator::new(opts.top_files, opts.top_dirs, opts.max_recorded_issues);
    let units = Walker::new(&shared, &mut root_acc).list_root();
    let queue = Mutex::new(units);

    let mut children = TopN::new(ScanOptions::MAX_TOP_ENTRIES);
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..opts.concurrency)
            .map(|_| {
                s.spawn(|| {
                    let mut acc =
                        Accumulator::new(opts.top_files, opts.top_dirs, opts.max_recorded_issues);
                    let mut results = Vec::new();
                    loop {
                        let next = queue.lock().map(|mut q| q.pop()).unwrap_or(None);
                        let Some(unit) = next else { break };
                        if cancel.is_cancelled() {
                            // Unwalked subtrees remain; the report is partial.
                            shared.aborted.store(true, Ordering::Relaxed);
                            break;
                        }
                        let summary = Walker::new(&shared, &mut acc).walk_subtree(unit);
                        results.push(summary);
                    }
                    (acc, results)
                })
            })
            .collect();

        while handles.iter().any(|h| !h.is_finished()) {
            std::thread::sleep(PROGRESS_INTERVAL);
            on_progress(shared.progress(started));
        }
        for h in handles {
            // A worker panic is a bug; treat its subtree as unmeasured rather than crash.
            match h.join() {
                Ok((acc, results)) => {
                    root_acc.merge(acc);
                    for r in results {
                        children.offer(r);
                    }
                }
                Err(_) => {
                    shared.issues.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    });
    on_progress(shared.progress(started));

    let status = if shared.aborted.load(Ordering::Relaxed) {
        ScanStatus::Cancelled
    } else {
        ScanStatus::Completed
    };
    let totals = ScanTotals {
        files: shared.files.load(Ordering::Relaxed),
        directories: shared.dirs.load(Ordering::Relaxed),
        symlinks: shared.symlinks.load(Ordering::Relaxed),
        other_entries: shared.others.load(Ordering::Relaxed),
        logical_bytes: shared.logical.load(Ordering::Relaxed),
        allocated_bytes: ALLOCATED_SIZE_SUPPORTED.then(|| shared.allocated.load(Ordering::Relaxed)),
        hardlink_duplicates: shared.hardlink_dups.load(Ordering::Relaxed),
        issues: shared.issues.load(Ordering::Relaxed),
    };
    let (top_files, top_dirs, issues) = root_acc.into_parts();
    Ok(ScanReport {
        root: root.display(),
        status,
        totals,
        root_children: children.into_sorted_vec(),
        top_files,
        top_dirs,
        issues,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}

#[cfg(test)]
mod read_only_guard {
    //! Fails if mutating filesystem APIs are introduced into the scanner.
    const SOURCES: &[(&str, &str)] = &[
        ("lib.rs", include_str!("lib.rs")),
        ("walk.rs", include_str!("walk.rs")),
    ];
    const FORBIDDEN: &[&str] = &[
        "remove_file",
        "remove_dir",
        "fs::rename",
        "fs::write",
        "fs::copy",
        "File::create",
        "OpenOptions",
        "set_permissions",
        "hard_link",
        "create_dir",
        "set_len",
    ];

    #[test]
    fn scanner_source_contains_no_mutating_fs_calls() {
        for (name, src) in SOURCES {
            // Ignore this guard module itself.
            let code = src.split("mod read_only_guard").next().unwrap_or(src);
            for f in FORBIDDEN {
                assert!(!code.contains(f), "{name} contains forbidden API `{f}`");
            }
        }
    }
}
