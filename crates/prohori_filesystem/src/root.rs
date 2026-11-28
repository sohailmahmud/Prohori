use std::io;
use std::path::{Path, PathBuf};

use prohori_core::{EntryKind, ProhoriError, Result};

use crate::{EntryMeta, entry_meta};

/// A validated scan root.
///
/// `path` is the canonical path. If the user selected a symlink to a directory,
/// the scan boundary is the canonical target, and `requested` keeps what they chose.
#[derive(Clone, Debug)]
pub struct ScanRoot {
    pub requested: PathBuf,
    pub path: PathBuf,
    pub meta: EntryMeta,
}

impl ScanRoot {
    /// Display form of the canonical root.
    pub fn display(&self) -> String {
        display_path(&self.path)
    }
}

/// Remove the Windows verbatim prefix (`\\?\`) for display only.
pub(crate) fn display_path(p: &Path) -> String {
    let s = p.to_string_lossy();
    s.strip_prefix(r"\\?\")
        .map(str::to_owned)
        .unwrap_or_else(|| s.into_owned())
}

/// Validate a user-selected directory before scanning.
pub fn validate_scan_root(requested: &Path) -> Result<ScanRoot> {
    if !requested.is_absolute() {
        return Err(ProhoriError::RootNotAbsolute(requested.to_path_buf()));
    }
    let canonical = std::fs::canonicalize(requested).map_err(|e| map_root_err(requested, e))?;
    let meta = entry_meta(&canonical).map_err(|e| map_root_err(requested, e))?;
    if meta.kind != EntryKind::Directory || meta.is_reparse_point {
        return Err(ProhoriError::RootNotDirectory(requested.to_path_buf()));
    }
    // Confirm the directory is listable now, so the UI gets a clear error up front.
    std::fs::read_dir(&canonical).map_err(|e| map_root_err(requested, e))?;
    Ok(ScanRoot {
        requested: requested.to_path_buf(),
        path: canonical,
        meta,
    })
}

fn map_root_err(p: &Path, e: io::Error) -> ProhoriError {
    match e.kind() {
        io::ErrorKind::NotFound => ProhoriError::RootNotFound(p.to_path_buf()),
        io::ErrorKind::PermissionDenied => ProhoriError::RootPermissionDenied(p.to_path_buf()),
        io::ErrorKind::NotADirectory => ProhoriError::RootNotDirectory(p.to_path_buf()),
        _ => ProhoriError::Io {
            path: p.to_path_buf(),
            source: e,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_relative() {
        assert!(matches!(
            validate_scan_root(Path::new("relative/dir")),
            Err(ProhoriError::RootNotAbsolute(_))
        ));
    }

    #[test]
    fn rejects_missing_and_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(matches!(
            validate_scan_root(&dir.path().join("missing")),
            Err(ProhoriError::RootNotFound(_))
        ));
        let f = dir.path().join("f");
        std::fs::write(&f, b"x").expect("write");
        assert!(matches!(
            validate_scan_root(&f),
            Err(ProhoriError::RootNotDirectory(_))
        ));
    }

    #[test]
    fn accepts_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = validate_scan_root(dir.path()).expect("valid");
        assert!(root.path.is_absolute());
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_root_resolves_to_canonical_target() {
        let dir = tempfile::tempdir().expect("tempdir");
        let target = dir.path().join("real");
        std::fs::create_dir(&target).expect("mkdir");
        let link = dir.path().join("alias");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        let root = validate_scan_root(&link).expect("valid");
        assert_eq!(root.path, std::fs::canonicalize(&target).expect("canon"));
        assert_eq!(root.requested, link);
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_root_is_permission_denied() {
        use std::os::unix::fs::PermissionsExt;
        if is_root_user() {
            return; // root bypasses permission bits
        }
        let dir = tempfile::tempdir().expect("tempdir");
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).expect("mkdir");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).expect("chmod");
        let res = validate_scan_root(&locked);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        assert!(matches!(res, Err(ProhoriError::RootPermissionDenied(_))));
    }

    #[cfg(unix)]
    fn is_root_user() -> bool {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata("/proc/self")
            .map(|m| m.uid() == 0)
            .unwrap_or(false)
    }
}
