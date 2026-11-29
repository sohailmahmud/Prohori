use std::ffi::OsStr;
use std::io::Write;
use std::os::fd::{AsFd, OwnedFd};
use std::path::{Path, PathBuf};

use prohori_core::EntryKind;
use rustix::fs::{AtFlags, FileType, Mode, OFlags, Stat};

use crate::{
    Identity, ORIGINAL_NOTE, PAYLOAD, QuarantineError, QuarantineStore, Result, Slot,
    remove_slot_shell,
};

fn to_identity(st: &Stat) -> Identity {
    let kind = match FileType::from_raw_mode(st.st_mode as _) {
        FileType::Directory => EntryKind::Directory,
        FileType::RegularFile => EntryKind::File,
        FileType::Symlink => EntryKind::Symlink,
        _ => EntryKind::Other,
    };
    #[allow(clippy::unnecessary_cast)]
    Identity {
        device: st.st_dev as u64,
        inode: st.st_ino as u64,
        kind,
        mtime_ns: (st.st_mtime as i64)
            .saturating_mul(1_000_000_000)
            .saturating_add(st.st_mtime_nsec as i64),
    }
}

pub(crate) fn lstat_identity(path: &Path) -> Result<Identity> {
    Ok(to_identity(
        &rustix::fs::lstat(path).map_err(std::io::Error::from)?,
    ))
}

/// Open a directory without following a final symlink.
fn open_dir(path: &Path) -> Result<OwnedFd> {
    rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|e| QuarantineError::Io(e.into()))
}

fn stat_at(dir: &OwnedFd, name: &OsStr) -> Result<Option<Identity>> {
    match rustix::fs::statat(dir.as_fd(), name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(st) => Ok(Some(to_identity(&st))),
        Err(rustix::io::Errno::NOENT) => Ok(None),
        Err(e) => Err(QuarantineError::Io(e.into())),
    }
}

/// Rename that fails instead of replacing an existing target.
fn rename_noreplace(from_dir: &OwnedFd, from: &OsStr, to_dir: &OwnedFd, to: &OsStr) -> Result<()> {
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios"
    ))]
    {
        match rustix::fs::renameat_with(
            from_dir.as_fd(),
            from,
            to_dir.as_fd(),
            to,
            rustix::fs::RenameFlags::NOREPLACE,
        ) {
            Ok(()) => Ok(()),
            Err(rustix::io::Errno::EXIST) => {
                Err(QuarantineError::Conflict(to.to_string_lossy().into_owned()))
            }
            Err(e) => Err(QuarantineError::Io(e.into())),
        }
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios"
    )))]
    {
        if stat_at(to_dir, to)?.is_some() {
            return Err(QuarantineError::Conflict(to.to_string_lossy().into_owned()));
        }
        rustix::fs::renameat(from_dir.as_fd(), from, to_dir.as_fd(), to)
            .map_err(|e| QuarantineError::Io(e.into()))
    }
}

fn split(path: &Path) -> Result<(&Path, &OsStr)> {
    let name = path
        .file_name()
        .ok_or_else(|| QuarantineError::Changed(format!("{} has no file name", path.display())))?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| QuarantineError::Changed(format!("{} has no parent", path.display())))?;
    Ok((parent, name))
}

pub(crate) fn move_in(
    _store: &QuarantineStore,
    source: &Path,
    expected: &Identity,
    expected_parent: &Identity,
    slot: &Slot,
) -> Result<PathBuf> {
    if !source.is_absolute() {
        return Err(QuarantineError::Changed(
            "source path is not absolute".into(),
        ));
    }
    let (parent, name) = split(source)?;

    // Pin the parent by handle and check it is the validated directory.
    let pfd = open_dir(parent).map_err(|e| {
        QuarantineError::Changed(format!("parent folder could not be opened safely ({e})"))
    })?;
    let pst = to_identity(&rustix::fs::fstat(pfd.as_fd()).map_err(std::io::Error::from)?);
    if !pst.same_object(expected_parent) {
        return Err(QuarantineError::Changed(
            "the parent folder was replaced".into(),
        ));
    }
    // Check the entry itself, including its modification time.
    match stat_at(&pfd, name)? {
        Some(id) if id == *expected => {}
        Some(id) if id.same_object(expected) => {
            return Err(QuarantineError::Changed(
                "it was modified since the preview".into(),
            ));
        }
        Some(_) => {
            return Err(QuarantineError::Changed(
                "it was replaced by a different file or folder".into(),
            ));
        }
        None => return Err(QuarantineError::Changed("it no longer exists".into())),
    }

    // Fresh slot; must not already exist.
    std::fs::create_dir(&slot.dir).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            QuarantineError::Conflict(slot.dir.display().to_string())
        } else {
            QuarantineError::Io(e)
        }
    })?;
    let abort = |e: QuarantineError| {
        remove_slot_shell(slot);
        e
    };
    let note = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(slot.dir.join(ORIGINAL_NOTE))
        .and_then(|mut f| writeln!(f, "{}", source.display()).and_then(|_| f.sync_all()));
    note.map_err(|e| abort(QuarantineError::Io(e)))?;
    let sfd = open_dir(&slot.dir).map_err(abort)?;

    rename_noreplace(&pfd, name, &sfd, OsStr::new(PAYLOAD)).map_err(abort)?;

    // Verify what arrived is the validated object; otherwise put it back.
    let moved = stat_at(&sfd, OsStr::new(PAYLOAD))?;
    if !moved.is_some_and(|m| m.same_object(expected)) {
        let back = rename_noreplace(&sfd, OsStr::new(PAYLOAD), &pfd, name);
        return Err(QuarantineError::Changed(match back {
            Ok(()) => "a different object was moved; it was put back".into(),
            Err(e) => format!(
                "a different object was moved and could not be put back ({e}); it remains in {}",
                slot.dir.display()
            ),
        }));
    }
    Ok(slot.payload())
}

pub(crate) fn restore(slot: &Slot, expected: &Identity, target: &Path) -> Result<()> {
    let (parent, name) = split(target)?;
    let sfd = open_dir(&slot.dir)?;
    match stat_at(&sfd, OsStr::new(PAYLOAD))? {
        Some(id) if id.same_object(expected) => {}
        Some(_) => {
            return Err(QuarantineError::Changed(
                "quarantined entry is not the one recorded".into(),
            ));
        }
        None => {
            return Err(QuarantineError::Changed(
                "quarantined entry is missing".into(),
            ));
        }
    }
    let tfd = match open_dir(parent) {
        Ok(fd) => fd,
        Err(QuarantineError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(QuarantineError::ParentMissing(parent.display().to_string()));
        }
        Err(e) => return Err(e),
    };
    if stat_at(&tfd, name)?.is_some() {
        return Err(QuarantineError::Conflict(target.display().to_string()));
    }
    rename_noreplace(&sfd, OsStr::new(PAYLOAD), &tfd, name).map_err(|e| match e {
        QuarantineError::Conflict(_) => QuarantineError::Conflict(target.display().to_string()),
        other => other,
    })?;
    if !stat_at(&tfd, name)?.is_some_and(|m| m.same_object(expected)) {
        return Err(QuarantineError::Changed(
            "restored entry could not be verified".into(),
        ));
    }
    remove_slot_shell(slot);
    Ok(())
}
