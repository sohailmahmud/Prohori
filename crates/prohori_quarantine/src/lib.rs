//! Quarantine store.
//!
//! **This is the only crate in the workspace that changes the filesystem.**
//! Every operation re-verifies file identity immediately before and after it
//! acts, relative to a directory handle opened without following links:
//!
//! - [`QuarantineStore::move_in`]: pin the source's parent directory by handle,
//!   check the parent and the entry are the validated objects, rename with
//!   no-replace semantics into a fresh slot, verify the moved entry, and move it
//!   back if it is not the validated one.
//! - [`QuarantineStore::restore`]: never overwrites; a missing parent or an
//!   occupied target is a conflict.
//! - [`QuarantineStore::purge`]: permanent deletion, confined to slots directly
//!   inside the store root, after an identity check.
//!
//! Identity is `(device, inode, kind)` plus modification time where stated. It is
//! available on Unix only; elsewhere every operation returns [`QuarantineError::Unsupported`].

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use prohori_core::EntryKind;

#[cfg(unix)]
mod unix;

/// Name of the moved entry inside a slot.
pub const PAYLOAD: &str = "payload";
/// Human-readable record of the original location, for manual recovery.
pub const ORIGINAL_NOTE: &str = "ORIGINAL_PATH.txt";

/// Whether identity-verified operations are available on this platform.
pub const SUPPORTED: bool = cfg!(unix);

/// Stable identity of a filesystem object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Identity {
    pub device: u64,
    pub inode: u64,
    pub kind: EntryKind,
    /// Modification time in nanoseconds since the epoch.
    pub mtime_ns: i64,
}

impl Identity {
    /// Same object (ignores mtime, which a directory rename may update).
    pub fn same_object(&self, other: &Identity) -> bool {
        self.device == other.device && self.inode == other.inode && self.kind == other.kind
    }
}

#[derive(Debug)]
pub enum QuarantineError {
    /// Identity checks are not available on this platform.
    Unsupported,
    /// The target changed since it was validated; nothing was moved (or it was moved back).
    Changed(String),
    /// Restore target already exists; nothing was overwritten.
    Conflict(String),
    /// Restore target's parent directory no longer exists.
    ParentMissing(String),
    /// The path is outside the quarantine store.
    OutsideStore(String),
    Io(io::Error),
}

impl fmt::Display for QuarantineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => write!(
                f,
                "identity-verified file operations are not supported on this platform"
            ),
            Self::Changed(s) => write!(f, "changed since it was checked: {s}"),
            Self::Conflict(s) => write!(
                f,
                "something already exists at {s}; nothing was overwritten"
            ),
            Self::ParentMissing(s) => write!(f, "the original folder no longer exists: {s}"),
            Self::OutsideStore(s) => write!(f, "refusing to act outside the quarantine store: {s}"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for QuarantineError {}

impl From<io::Error> for QuarantineError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, QuarantineError>;

/// Identity of `path` without following a final symlink.
pub fn identity(path: &Path) -> Result<Identity> {
    #[cfg(unix)]
    {
        unix::lstat_identity(path)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(QuarantineError::Unsupported)
    }
}

/// `Ok(None)` if the path does not exist.
pub fn identity_if_exists(path: &Path) -> Result<Option<Identity>> {
    match identity(path) {
        Ok(i) => Ok(Some(i)),
        Err(QuarantineError::Io(e)) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Can the current user move `path` (write+search on its parent; write on a
/// directory itself, which rename needs to update `..`)? `Err` holds a reason.
pub fn check_movable(path: &Path, is_dir: bool) -> std::result::Result<(), String> {
    #[cfg(unix)]
    {
        use rustix::fs::Access;
        let parent = path.parent().ok_or("no parent folder")?;
        rustix::fs::access(parent, Access::WRITE_OK | Access::EXEC_OK)
            .map_err(|e| format!("no permission to change {} ({e})", parent.display()))?;
        if is_dir {
            rustix::fs::access(path, Access::WRITE_OK)
                .map_err(|e| format!("no permission to move this folder ({e})"))?;
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let _ = (path, is_dir);
        Err("permission checks are not implemented on this platform".into())
    }
}

/// Create (if needed) Prohori's own data directory with owner-only access on
/// Unix. Its database records paths and folder names, which other local users
/// should not be able to read. Refuses a directory that is a link.
pub fn secure_private_dir(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)?;
    let md = std::fs::symlink_metadata(path)?;
    if !md.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "data directory is not a plain directory",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// A slot inside the store holding one quarantined entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub dir: PathBuf,
}

impl Slot {
    pub fn payload(&self) -> PathBuf {
        self.dir.join(PAYLOAD)
    }
}

pub struct QuarantineStore {
    root: PathBuf,
    root_identity: Identity,
}

impl QuarantineStore {
    /// Open (creating if needed, owner-only permissions) the store at `root`.
    pub fn open(root: &Path) -> Result<Self> {
        if !SUPPORTED {
            return Err(QuarantineError::Unsupported);
        }
        std::fs::create_dir_all(root)?;
        let id = identity(root)?;
        if id.kind != EntryKind::Directory {
            return Err(QuarantineError::Changed(
                "quarantine root is not a plain directory".into(),
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700))?;
        }
        let root = std::fs::canonicalize(root)?;
        Ok(Self {
            root_identity: identity(&root)?,
            root,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Device of the store; only entries on this device can be quarantined.
    pub fn device(&self) -> u64 {
        self.root_identity.device
    }

    /// The slot for a journal item. Slot names are derived from ids, never from user paths.
    pub fn slot_for(&self, operation_id: i64, item_id: i64) -> Slot {
        Slot {
            dir: self.root.join(format!("op-{operation_id}-item-{item_id}")),
        }
    }

    /// Confirms `slot` is a direct child of the store root with a Prohori slot name.
    pub fn check_slot(&self, slot: &Slot) -> Result<()> {
        let name = slot
            .dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        let ok = slot.dir.parent() == Some(self.root.as_path())
            && name
                .as_deref()
                .is_some_and(|n| n.starts_with("op-") && n.contains("-item-"));
        if ok {
            Ok(())
        } else {
            Err(QuarantineError::OutsideStore(
                slot.dir.display().to_string(),
            ))
        }
    }

    /// Move `source` into `slot` if, at the moment of the move, the source and
    /// its parent are exactly the validated objects.
    pub fn move_in(
        &self,
        source: &Path,
        expected: &Identity,
        expected_parent: &Identity,
        slot: &Slot,
    ) -> Result<PathBuf> {
        self.check_slot(slot)?;
        #[cfg(unix)]
        {
            unix::move_in(self, source, expected, expected_parent, slot)
        }
        #[cfg(not(unix))]
        {
            let _ = (source, expected, expected_parent);
            Err(QuarantineError::Unsupported)
        }
    }

    /// Move a quarantined payload back to `target` without overwriting anything.
    pub fn restore(&self, slot: &Slot, expected: &Identity, target: &Path) -> Result<()> {
        self.check_slot(slot)?;
        #[cfg(unix)]
        {
            unix::restore(slot, expected, target)
        }
        #[cfg(not(unix))]
        {
            let _ = (expected, target);
            Err(QuarantineError::Unsupported)
        }
    }

    /// Permanently delete a quarantined payload and its slot.
    pub fn purge(&self, slot: &Slot, expected: &Identity) -> Result<()> {
        self.check_slot(slot)?;
        let payload = slot.payload();
        match identity_if_exists(&payload)? {
            None => {}
            Some(id) if id.same_object(expected) => match id.kind {
                // std's remove_dir_all does not follow symlinks and is hardened
                // against symlink races on Unix (CVE-2022-21658 fix).
                EntryKind::Directory => std::fs::remove_dir_all(&payload)?,
                _ => std::fs::remove_file(&payload)?,
            },
            Some(_) => {
                return Err(QuarantineError::Changed(
                    "quarantined entry is not the one recorded".into(),
                ));
            }
        }
        remove_slot_shell(slot);
        Ok(())
    }

    /// Current state of a slot and its original location, for restart reconciliation.
    pub fn inspect(
        &self,
        slot: &Slot,
        original: &Path,
    ) -> Result<(Option<Identity>, Option<Identity>)> {
        self.check_slot(slot)?;
        Ok((
            identity_if_exists(original)?,
            identity_if_exists(&slot.payload())?,
        ))
    }

    /// Remove an empty slot left behind by an aborted move.
    pub fn discard_empty_slot(&self, slot: &Slot) -> Result<()> {
        self.check_slot(slot)?;
        if identity_if_exists(&slot.payload())?.is_some() {
            return Err(QuarantineError::Changed("slot is not empty".into()));
        }
        remove_slot_shell(slot);
        Ok(())
    }
}

/// Remove the note file and the (then empty) slot directory. Never recursive.
pub(crate) fn remove_slot_shell(slot: &Slot) {
    let _ = std::fs::remove_file(slot.dir.join(ORIGINAL_NOTE));
    let _ = std::fs::remove_dir(&slot.dir);
}

#[cfg(all(test, unix))]
mod tests;
