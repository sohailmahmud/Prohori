use std::fs::Metadata;
use std::io;
use std::path::Path;

use prohori_core::{EntryKind, IssueKind};

use crate::platform;

/// Platform file identity (device + inode / volume serial + file index).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileId {
    pub device: u64,
    pub inode: u64,
}

/// Metadata about one entry, obtained **without following symbolic links**.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryMeta {
    pub kind: EntryKind,
    pub logical_size: u64,
    pub allocated_size: Option<u64>,
    pub device: Option<u64>,
    pub file_id: Option<FileId>,
    /// Number of hard links, where known.
    pub link_count: Option<u64>,
    /// Windows reparse point (junction, mount point, symlink, cloud placeholder).
    pub is_reparse_point: bool,
}

impl EntryMeta {
    pub fn from_metadata(md: &Metadata) -> Self {
        let ft = md.file_type();
        let is_reparse_point = platform::is_reparse_point(md);
        let kind = if ft.is_symlink() {
            EntryKind::Symlink
        } else if ft.is_dir() {
            EntryKind::Directory
        } else if ft.is_file() {
            EntryKind::File
        } else {
            EntryKind::Other
        };
        EntryMeta {
            kind,
            logical_size: if kind == EntryKind::Directory {
                0
            } else {
                md.len()
            },
            allocated_size: platform::allocated_size(md),
            device: platform::device_id(md),
            file_id: platform::file_id(md),
            link_count: platform::link_count(md),
            is_reparse_point,
        }
    }

    /// True if this is a directory that it is safe to descend into:
    /// not a symlink and not a reparse point.
    pub fn is_traversable_dir(&self) -> bool {
        self.kind == EntryKind::Directory && !self.is_reparse_point
    }
}

/// `lstat`-style metadata for `path`. Never follows a final symlink.
pub fn entry_meta(path: &Path) -> io::Result<EntryMeta> {
    std::fs::symlink_metadata(path).map(|md| EntryMeta::from_metadata(&md))
}

/// Map an I/O error to the scan issue category shown to the user.
pub fn issue_kind_for(err: &io::Error) -> IssueKind {
    match err.kind() {
        io::ErrorKind::PermissionDenied => IssueKind::PermissionDenied,
        io::ErrorKind::NotFound => IssueKind::Vanished,
        _ => IssueKind::Io,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_and_dir_kinds() {
        let dir = tempfile::tempdir().expect("tempdir");
        let f = dir.path().join("a.bin");
        std::fs::write(&f, vec![0u8; 1234]).expect("write");
        let m = entry_meta(&f).expect("meta");
        assert_eq!(m.kind, EntryKind::File);
        assert_eq!(m.logical_size, 1234);
        let d = entry_meta(dir.path()).expect("meta");
        assert_eq!(d.kind, EntryKind::Directory);
        assert_eq!(d.logical_size, 0);
        assert!(d.is_traversable_dir());
    }

    #[cfg(unix)]
    #[test]
    fn symlink_to_dir_is_not_traversable() {
        let dir = tempfile::tempdir().expect("tempdir");
        let target = dir.path().join("target");
        std::fs::create_dir(&target).expect("mkdir");
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        let m = entry_meta(&link).expect("meta");
        assert_eq!(m.kind, EntryKind::Symlink);
        assert!(!m.is_traversable_dir());
    }

    #[test]
    fn missing_path_maps_to_vanished() {
        let dir = tempfile::tempdir().expect("tempdir");
        let err = entry_meta(&dir.path().join("nope")).expect_err("missing");
        assert_eq!(issue_kind_for(&err), IssueKind::Vanished);
    }
}
