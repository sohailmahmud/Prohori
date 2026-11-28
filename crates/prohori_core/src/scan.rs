use crate::{ProhoriError, Result};

/// Options that bound a scan. All limits are enforced by the scanner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanOptions {
    /// Number of worker threads. Clamped to `1..=MAX_CONCURRENCY`.
    pub concurrency: usize,
    /// Do not descend into directories on a different device/volume than the root.
    pub stay_on_filesystem: bool,
    /// How many of the largest files to keep in the report.
    pub top_files: usize,
    /// How many of the largest directories to keep in the report.
    pub top_dirs: usize,
    /// Maximum number of issues recorded individually (the total is always counted).
    pub max_recorded_issues: usize,
}

impl ScanOptions {
    pub const MAX_CONCURRENCY: usize = 16;
    pub const MAX_TOP_ENTRIES: usize = 1_000;
    pub const MAX_RECORDED_ISSUES: usize = 10_000;

    pub fn validate(&self) -> Result<()> {
        if self.concurrency == 0 || self.concurrency > Self::MAX_CONCURRENCY {
            return Err(ProhoriError::InvalidOptions(format!(
                "concurrency must be between 1 and {}",
                Self::MAX_CONCURRENCY
            )));
        }
        if self.top_files > Self::MAX_TOP_ENTRIES || self.top_dirs > Self::MAX_TOP_ENTRIES {
            return Err(ProhoriError::InvalidOptions(format!(
                "top entry limits must not exceed {}",
                Self::MAX_TOP_ENTRIES
            )));
        }
        if self.max_recorded_issues > Self::MAX_RECORDED_ISSUES {
            return Err(ProhoriError::InvalidOptions(format!(
                "max_recorded_issues must not exceed {}",
                Self::MAX_RECORDED_ISSUES
            )));
        }
        Ok(())
    }
}

impl Default for ScanOptions {
    fn default() -> Self {
        let cpus = std::thread::available_parallelism().map_or(2, |n| n.get());
        Self {
            concurrency: cpus.clamp(1, 8),
            stay_on_filesystem: true,
            top_files: 50,
            top_dirs: 50,
            max_recorded_issues: 1_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
    Other,
}

impl EntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::File => "file",
            EntryKind::Directory => "directory",
            EntryKind::Symlink => "symlink",
            EntryKind::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "file" => EntryKind::File,
            "directory" => EntryKind::Directory,
            "symlink" => EntryKind::Symlink,
            "other" => EntryKind::Other,
            _ => return None,
        })
    }
}

/// Size information about one file or directory in a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntrySummary {
    /// Display path. Lossy for non-UTF-8 names; never use it as proof of identity.
    pub path: String,
    pub kind: EntryKind,
    /// Sum of logical (apparent) file sizes.
    pub logical_bytes: u64,
    /// Sum of allocated sizes, when the platform reports it.
    pub allocated_bytes: Option<u64>,
    /// Number of files counted (1 for a file).
    pub file_count: u64,
    /// `false` if the scan was cancelled before this directory was fully traversed,
    /// or if parts of it could not be read.
    pub complete: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IssueKind {
    PermissionDenied,
    /// The entry disappeared between listing and inspection.
    Vanished,
    /// A directory on another device/volume was not entered.
    MountBoundarySkipped,
    /// A Windows reparse point (junction, mount point) was not entered.
    ReparsePointSkipped,
    /// Any other I/O failure.
    Io,
}

impl IssueKind {
    pub fn as_str(self) -> &'static str {
        match self {
            IssueKind::PermissionDenied => "permission_denied",
            IssueKind::Vanished => "vanished",
            IssueKind::MountBoundarySkipped => "mount_boundary_skipped",
            IssueKind::ReparsePointSkipped => "reparse_point_skipped",
            IssueKind::Io => "io",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "permission_denied" => IssueKind::PermissionDenied,
            "vanished" => IssueKind::Vanished,
            "mount_boundary_skipped" => IssueKind::MountBoundarySkipped,
            "reparse_point_skipped" => IssueKind::ReparsePointSkipped,
            "io" => IssueKind::Io,
            _ => return None,
        })
    }

    /// Whether this issue means data *inside the scan boundary* could not be measured.
    ///
    /// Mount-boundary and reparse-point skips are deliberate exclusions, and a
    /// vanished entry no longer exists, so none of those make a directory incomplete.
    pub fn makes_incomplete(self) -> bool {
        matches!(self, IssueKind::PermissionDenied | IssueKind::Io)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanIssue {
    pub kind: IssueKind,
    pub path: String,
    pub message: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScanTotals {
    pub files: u64,
    pub directories: u64,
    /// Symbolic links encountered (counted, never followed).
    pub symlinks: u64,
    /// Sockets, FIFOs, devices and other non-regular entries.
    pub other_entries: u64,
    pub logical_bytes: u64,
    /// `None` when the platform does not report allocated size.
    pub allocated_bytes: Option<u64>,
    /// Extra paths to an already-counted hard-linked file (not double counted).
    pub hardlink_duplicates: u64,
    pub issues: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanProgress {
    pub files: u64,
    pub directories: u64,
    pub logical_bytes: u64,
    pub issues: u64,
    pub current_path: Option<String>,
    pub elapsed_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanStatus {
    Running,
    Completed,
    Cancelled,
    Failed,
    /// The engine stopped (crash, quit) while the scan was running.
    Interrupted,
}

impl ScanStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ScanStatus::Running => "running",
            ScanStatus::Completed => "completed",
            ScanStatus::Cancelled => "cancelled",
            ScanStatus::Failed => "failed",
            ScanStatus::Interrupted => "interrupted",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "running" => ScanStatus::Running,
            "completed" => ScanStatus::Completed,
            "cancelled" => ScanStatus::Cancelled,
            "failed" => ScanStatus::Failed,
            "interrupted" => ScanStatus::Interrupted,
            _ => return None,
        })
    }
}

/// The measured result of a read-only scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanReport {
    pub root: String,
    pub status: ScanStatus,
    pub totals: ScanTotals,
    /// Immediate children of the root, largest first. Root-level files are not included.
    pub root_children: Vec<EntrySummary>,
    pub top_files: Vec<EntrySummary>,
    /// Largest directories at any depth below the root, largest first.
    pub top_dirs: Vec<EntrySummary>,
    /// Up to `max_recorded_issues` issues; `totals.issues` has the full count.
    pub issues: Vec<ScanIssue>,
    pub duration_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_options_are_valid() {
        ScanOptions::default().validate().expect("defaults valid");
    }

    #[test]
    fn rejects_zero_and_excess_concurrency() {
        let mut o = ScanOptions {
            concurrency: 0,
            ..ScanOptions::default()
        };
        assert!(o.validate().is_err());
        o.concurrency = ScanOptions::MAX_CONCURRENCY + 1;
        assert!(o.validate().is_err());
    }

    #[test]
    fn enum_string_round_trips() {
        for s in [
            ScanStatus::Running,
            ScanStatus::Completed,
            ScanStatus::Cancelled,
            ScanStatus::Failed,
            ScanStatus::Interrupted,
        ] {
            assert_eq!(ScanStatus::parse(s.as_str()), Some(s));
        }
        for k in [
            IssueKind::PermissionDenied,
            IssueKind::Vanished,
            IssueKind::MountBoundarySkipped,
            IssueKind::ReparsePointSkipped,
            IssueKind::Io,
        ] {
            assert_eq!(IssueKind::parse(k.as_str()), Some(k));
        }
        for k in [
            EntryKind::File,
            EntryKind::Directory,
            EntryKind::Symlink,
            EntryKind::Other,
        ] {
            assert_eq!(EntryKind::parse(k.as_str()), Some(k));
        }
    }
}
