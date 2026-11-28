//! Bounded aggregation for scan results.
//!
//! The analyzer never stores a full inventory. It keeps a fixed number of the
//! largest entries plus a capped list of issues, so memory stays constant no
//! matter how many files a scan visits.

mod top_n;

pub use top_n::TopN;

use prohori_core::{EntrySummary, ScanIssue};

/// Per-worker accumulator. Workers own one each; they are merged at the end.
#[derive(Debug)]
pub struct Accumulator {
    pub top_files: TopN,
    pub top_dirs: TopN,
    issues: Vec<ScanIssue>,
    issue_cap: usize,
}

impl Accumulator {
    pub fn new(top_files: usize, top_dirs: usize, issue_cap: usize) -> Self {
        Self {
            top_files: TopN::new(top_files),
            top_dirs: TopN::new(top_dirs),
            issues: Vec::new(),
            issue_cap,
        }
    }

    pub fn offer_file(&mut self, entry: EntrySummary) {
        self.top_files.offer(entry);
    }

    pub fn offer_dir(&mut self, entry: EntrySummary) {
        self.top_dirs.offer(entry);
    }

    /// Record an issue if the cap allows. Returns whether it was stored.
    pub fn record_issue(&mut self, issue: ScanIssue) -> bool {
        if self.issues.len() < self.issue_cap {
            self.issues.push(issue);
            true
        } else {
            false
        }
    }

    pub fn merge(&mut self, other: Accumulator) {
        self.top_files.merge(other.top_files);
        self.top_dirs.merge(other.top_dirs);
        for issue in other.issues {
            if !self.record_issue(issue) {
                break;
            }
        }
    }

    pub fn into_parts(self) -> (Vec<EntrySummary>, Vec<EntrySummary>, Vec<ScanIssue>) {
        (
            self.top_files.into_sorted_vec(),
            self.top_dirs.into_sorted_vec(),
            self.issues,
        )
    }
}

/// Sort entries largest first, breaking ties by path for deterministic output.
pub fn sort_largest_first(entries: &mut [EntrySummary]) {
    entries.sort_by(|a, b| {
        b.logical_bytes
            .cmp(&a.logical_bytes)
            .then_with(|| a.path.cmp(&b.path))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use prohori_core::{EntryKind, IssueKind};

    fn file(path: &str, size: u64) -> EntrySummary {
        EntrySummary {
            path: path.into(),
            kind: EntryKind::File,
            logical_bytes: size,
            allocated_bytes: None,
            file_count: 1,
            complete: true,
        }
    }

    #[test]
    fn merge_keeps_global_top() {
        let mut a = Accumulator::new(2, 2, 10);
        let mut b = Accumulator::new(2, 2, 10);
        a.offer_file(file("a1", 10));
        a.offer_file(file("a2", 1));
        b.offer_file(file("b1", 5));
        b.offer_file(file("b2", 20));
        a.merge(b);
        let (files, _, _) = a.into_parts();
        let names: Vec<_> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(names, ["b2", "a1"]);
    }

    #[test]
    fn issue_cap_is_enforced_across_merge() {
        let issue = |p: &str| ScanIssue {
            kind: IssueKind::PermissionDenied,
            path: p.into(),
            message: String::new(),
        };
        let mut a = Accumulator::new(1, 1, 2);
        assert!(a.record_issue(issue("1")));
        let mut b = Accumulator::new(1, 1, 2);
        b.record_issue(issue("2"));
        b.record_issue(issue("3"));
        a.merge(b);
        assert!(!a.record_issue(issue("4")));
        let (_, _, issues) = a.into_parts();
        assert_eq!(issues.len(), 2);
    }
}
