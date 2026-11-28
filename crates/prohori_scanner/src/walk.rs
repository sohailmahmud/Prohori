use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use prohori_analyzer::Accumulator;
use prohori_core::{
    CancelToken, EntryKind, EntrySummary, IssueKind, ScanIssue, ScanOptions, ScanProgress,
};
use prohori_filesystem::{EntryMeta, FileId, ScanRoot, issue_kind_for};

/// State shared by all workers of one scan.
pub(crate) struct Shared<'a> {
    root: &'a ScanRoot,
    opts: &'a ScanOptions,
    cancel: &'a CancelToken,
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    pub symlinks: AtomicU64,
    pub others: AtomicU64,
    pub logical: AtomicU64,
    pub allocated: AtomicU64,
    pub hardlink_dups: AtomicU64,
    pub issues: AtomicU64,
    /// Set when cancellation actually cut work short (not merely requested late).
    pub aborted: AtomicBool,
    /// Identities of multiply-linked files already counted. Only files with
    /// `nlink > 1` are inserted, so this stays small in practice.
    seen_links: Mutex<HashSet<FileId>>,
    current: Mutex<Option<String>>,
}

impl<'a> Shared<'a> {
    pub fn new(root: &'a ScanRoot, opts: &'a ScanOptions, cancel: &'a CancelToken) -> Self {
        Self {
            root,
            opts,
            cancel,
            files: AtomicU64::new(0),
            dirs: AtomicU64::new(0),
            symlinks: AtomicU64::new(0),
            others: AtomicU64::new(0),
            logical: AtomicU64::new(0),
            allocated: AtomicU64::new(0),
            hardlink_dups: AtomicU64::new(0),
            issues: AtomicU64::new(0),
            aborted: AtomicBool::new(false),
            seen_links: Mutex::new(HashSet::new()),
            current: Mutex::new(None),
        }
    }

    pub fn progress(&self, started: Instant) -> ScanProgress {
        ScanProgress {
            files: self.files.load(Ordering::Relaxed),
            directories: self.dirs.load(Ordering::Relaxed),
            logical_bytes: self.logical.load(Ordering::Relaxed),
            issues: self.issues.load(Ordering::Relaxed),
            current_path: self.current.lock().ok().and_then(|c| c.clone()),
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        }
    }
}

/// Sizes accumulated for one directory while it is being walked.
#[derive(Default)]
struct Sums {
    logical: u64,
    allocated: u64,
    files: u64,
    complete: bool,
}

struct Frame {
    path: PathBuf,
    pending: Vec<OsString>,
    sums: Sums,
}

pub(crate) struct Walker<'s, 'a> {
    shared: &'s Shared<'a>,
    acc: &'s mut Accumulator,
}

impl<'s, 'a> Walker<'s, 'a> {
    pub fn new(shared: &'s Shared<'a>, acc: &'s mut Accumulator) -> Self {
        Self { shared, acc }
    }

    /// List the root, account for files directly in it, and return the
    /// subdirectories to distribute to workers.
    pub fn list_root(&mut self) -> Vec<PathBuf> {
        let root = self.shared.root.path.clone();
        let mut sums = Sums {
            complete: true,
            ..Sums::default()
        };
        let pending = self.read_dir(&root, &mut sums);
        pending.into_iter().map(|n| root.join(n)).collect()
    }

    /// Walk one subtree depth-first and return its summary.
    pub fn walk_subtree(&mut self, dir: PathBuf) -> EntrySummary {
        let mut stack = vec![self.open(dir)];
        loop {
            if self.shared.cancel.is_cancelled() {
                self.shared.aborted.store(true, Ordering::Relaxed);
                return self.unwind_cancelled(stack);
            }
            let Some(top) = stack.last_mut() else {
                unreachable!("stack is never empty inside the loop")
            };
            if let Some(name) = top.pending.pop() {
                let child = top.path.join(name);
                let frame = self.open(child);
                stack.push(frame);
                continue;
            }
            let Some(done) = stack.pop() else {
                unreachable!("stack checked non-empty above")
            };
            let summary = self.dir_summary(&done);
            match stack.last_mut() {
                Some(parent) => {
                    add(&mut parent.sums, &done.sums);
                    if self.acc.top_dirs.would_accept(summary.logical_bytes) {
                        self.acc.offer_dir(summary);
                    }
                }
                None => {
                    self.acc.offer_dir(summary.clone());
                    return summary;
                }
            }
        }
    }

    fn open(&mut self, path: PathBuf) -> Frame {
        if let Ok(mut c) = self.shared.current.try_lock() {
            *c = Some(path.to_string_lossy().into_owned());
        }
        let mut sums = Sums {
            complete: true,
            ..Sums::default()
        };
        let pending = self.read_dir(&path, &mut sums);
        Frame {
            path,
            pending,
            sums,
        }
    }

    /// Read one directory listing, accounting for every non-directory entry and
    /// returning the names of subdirectories that should be entered.
    fn read_dir(&mut self, dir: &Path, sums: &mut Sums) -> Vec<OsString> {
        let mut subdirs = Vec::new();
        let rd = match std::fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(e) => {
                self.issue(dir, &e, sums);
                return subdirs;
            }
        };
        for item in rd {
            if self.shared.cancel.is_cancelled() {
                self.shared.aborted.store(true, Ordering::Relaxed);
                sums.complete = false;
                break;
            }
            let entry = match item {
                Ok(entry) => entry,
                Err(e) => {
                    self.issue(dir, &e, sums);
                    continue;
                }
            };
            // DirEntry::metadata does not traverse symlinks on any platform.
            let meta = match entry.metadata() {
                Ok(md) => EntryMeta::from_metadata(&md),
                Err(e) => {
                    self.issue(&entry.path(), &e, sums);
                    continue;
                }
            };
            match meta.kind {
                EntryKind::Directory => {
                    if meta.is_reparse_point {
                        self.skip(&entry.path(), IssueKind::ReparsePointSkipped, sums);
                    } else if self.crosses_mount(&meta) {
                        self.skip(&entry.path(), IssueKind::MountBoundarySkipped, sums);
                    } else {
                        self.shared.dirs.fetch_add(1, Ordering::Relaxed);
                        subdirs.push(entry.file_name());
                    }
                }
                EntryKind::Symlink => {
                    self.shared.symlinks.fetch_add(1, Ordering::Relaxed);
                    self.count_bytes(&meta, sums);
                }
                EntryKind::Other => {
                    self.shared.others.fetch_add(1, Ordering::Relaxed);
                }
                EntryKind::File => self.file(&entry.path(), &meta, sums),
            }
        }
        subdirs
    }

    fn file(&mut self, path: &Path, meta: &EntryMeta, sums: &mut Sums) {
        if meta.link_count.is_some_and(|n| n > 1)
            && let Some(id) = meta.file_id
        {
            let first = self
                .shared
                .seen_links
                .lock()
                .map(|mut s| s.insert(id))
                .unwrap_or(true);
            if !first {
                self.shared.hardlink_dups.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
        self.shared.files.fetch_add(1, Ordering::Relaxed);
        sums.files += 1;
        self.count_bytes(meta, sums);
        if self.acc.top_files.would_accept(meta.logical_size) {
            self.acc.offer_file(EntrySummary {
                path: path.to_string_lossy().into_owned(),
                kind: EntryKind::File,
                logical_bytes: meta.logical_size,
                allocated_bytes: meta.allocated_size,
                file_count: 1,
                complete: true,
            });
        }
    }

    fn count_bytes(&self, meta: &EntryMeta, sums: &mut Sums) {
        sums.logical = sums.logical.saturating_add(meta.logical_size);
        self.shared
            .logical
            .fetch_add(meta.logical_size, Ordering::Relaxed);
        if let Some(a) = meta.allocated_size {
            sums.allocated = sums.allocated.saturating_add(a);
            self.shared.allocated.fetch_add(a, Ordering::Relaxed);
        }
    }

    fn crosses_mount(&self, meta: &EntryMeta) -> bool {
        self.shared.opts.stay_on_filesystem
            && matches!((meta.device, self.shared.root.meta.device), (Some(d), Some(r)) if d != r)
    }

    fn dir_summary(&self, frame: &Frame) -> EntrySummary {
        EntrySummary {
            path: frame.path.to_string_lossy().into_owned(),
            kind: EntryKind::Directory,
            logical_bytes: frame.sums.logical,
            allocated_bytes: prohori_filesystem::ALLOCATED_SIZE_SUPPORTED
                .then_some(frame.sums.allocated),
            file_count: frame.sums.files,
            complete: frame.sums.complete,
        }
    }

    /// On cancellation: roll partial sums up to the subtree root, mark everything
    /// incomplete, and do not offer partially measured directories as "largest".
    fn unwind_cancelled(&mut self, mut stack: Vec<Frame>) -> EntrySummary {
        while let Some(mut done) = stack.pop() {
            done.sums.complete = false;
            match stack.last_mut() {
                Some(parent) => add(&mut parent.sums, &done.sums),
                None => return self.dir_summary(&done),
            }
        }
        unreachable!("walk_subtree always starts with one frame")
    }

    fn issue(&mut self, path: &Path, err: &std::io::Error, sums: &mut Sums) {
        let kind = issue_kind_for(err);
        if kind.makes_incomplete() {
            sums.complete = false;
        }
        self.record(kind, path, err.to_string());
    }

    fn skip(&mut self, path: &Path, kind: IssueKind, sums: &mut Sums) {
        if kind.makes_incomplete() {
            sums.complete = false;
        }
        let msg = match kind {
            IssueKind::MountBoundarySkipped => "on a different filesystem; not entered",
            IssueKind::ReparsePointSkipped => "reparse point (junction/mount); not entered",
            _ => "skipped",
        };
        self.record(kind, path, msg.to_owned());
    }

    fn record(&mut self, kind: IssueKind, path: &Path, message: String) {
        self.shared.issues.fetch_add(1, Ordering::Relaxed);
        self.acc.record_issue(ScanIssue {
            kind,
            path: path.to_string_lossy().into_owned(),
            message,
        });
    }
}

fn add(parent: &mut Sums, child: &Sums) {
    parent.logical = parent.logical.saturating_add(child.logical);
    parent.allocated = parent.allocated.saturating_add(child.allocated);
    parent.files = parent.files.saturating_add(child.files);
    parent.complete &= child.complete;
}
