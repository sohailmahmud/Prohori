use std::fs;
use std::path::Path;

use super::*;

struct Fx {
    _t: tempfile::TempDir,
    store: QuarantineStore,
    home: PathBuf,
}

fn fx() -> Fx {
    let t = tempfile::tempdir().expect("tempdir");
    let store = QuarantineStore::open(&t.path().join("data/quarantine")).expect("store");
    let home = fs::canonicalize(t.path()).expect("canon").join("home");
    fs::create_dir_all(home.join(".claude/cache/sub")).expect("mkdir");
    fs::write(home.join(".claude/cache/changelog.md"), b"hello").expect("write");
    fs::write(home.join(".claude/cache/sub/x.bin"), vec![1u8; 100]).expect("write");
    Fx { _t: t, store, home }
}

fn ids(p: &Path) -> (Identity, Identity) {
    (
        identity(p).expect("id"),
        identity(p.parent().expect("parent")).expect("pid"),
    )
}

#[test]
fn store_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let f = fx();
    let mode = fs::metadata(f.store.root())
        .expect("meta")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o700);
}

#[test]
fn move_in_then_restore_round_trip() {
    let f = fx();
    let src = f.home.join(".claude/cache");
    let (id, pid) = ids(&src);
    let slot = f.store.slot_for(1, 1);
    let payload = f.store.move_in(&src, &id, &pid, &slot).expect("move");
    assert!(!src.exists());
    assert!(identity(&payload).expect("id").same_object(&id));
    assert_eq!(
        fs::read(payload.join("sub/x.bin")).expect("read").len(),
        100
    );
    let note = fs::read_to_string(slot.dir.join(ORIGINAL_NOTE)).expect("note");
    assert_eq!(note.trim(), src.display().to_string());

    f.store.restore(&slot, &id, &src).expect("restore");
    assert_eq!(fs::read(src.join("changelog.md")).expect("read"), b"hello");
    assert!(!slot.dir.exists(), "empty slot removed after restore");
}

#[test]
fn moving_a_file_works() {
    let f = fx();
    let src = f.home.join(".claude/cache/changelog.md");
    let (id, pid) = ids(&src);
    let slot = f.store.slot_for(2, 7);
    f.store.move_in(&src, &id, &pid, &slot).expect("move");
    assert!(!src.exists());
    assert_eq!(fs::read(slot.payload()).expect("read"), b"hello");
}

#[test]
fn modified_after_preview_is_refused_and_slot_cleaned() {
    let f = fx();
    let src = f.home.join(".claude/cache");
    let (id, pid) = ids(&src);
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(src.join("new-file"), b"x").expect("write"); // bumps the directory mtime
    let slot = f.store.slot_for(1, 2);
    let err = f
        .store
        .move_in(&src, &id, &pid, &slot)
        .expect_err("must refuse");
    assert!(matches!(err, QuarantineError::Changed(_)), "{err}");
    assert!(src.exists());
    assert!(!slot.dir.exists());
}

#[test]
fn replaced_entry_is_refused() {
    let f = fx();
    let src = f.home.join(".claude/cache");
    let (id, pid) = ids(&src);
    fs::rename(&src, f.home.join("elsewhere")).expect("rename");
    fs::create_dir(&src).expect("mkdir");
    let err = f
        .store
        .move_in(&src, &id, &pid, &f.store.slot_for(1, 3))
        .expect_err("refuse");
    assert!(err.to_string().contains("replaced"), "{err}");
    assert!(src.exists() && f.home.join("elsewhere/changelog.md").exists());
}

#[test]
fn replaced_parent_is_refused() {
    let f = fx();
    let src = f.home.join(".claude/cache");
    let (id, pid) = ids(&src);
    // Swap the whole parent folder for a different one at the same path.
    fs::rename(f.home.join(".claude"), f.home.join(".claude-old")).expect("rename");
    fs::create_dir_all(&src).expect("mkdir");
    let err = f
        .store
        .move_in(&src, &id, &pid, &f.store.slot_for(1, 4))
        .expect_err("refuse");
    assert!(err.to_string().contains("parent"), "{err}");
    assert!(src.exists());
}

#[test]
fn symlink_swapped_in_is_refused_and_target_untouched() {
    let f = fx();
    let src = f.home.join(".claude/cache");
    let (id, pid) = ids(&src);
    let precious = f.home.join("precious");
    fs::create_dir(&precious).expect("mkdir");
    fs::write(precious.join("work.txt"), b"important").expect("write");
    fs::rename(&src, f.home.join("cache-moved")).expect("rename");
    std::os::unix::fs::symlink(&precious, &src).expect("symlink");
    let err = f
        .store
        .move_in(&src, &id, &pid, &f.store.slot_for(1, 5))
        .expect_err("refuse");
    assert!(matches!(err, QuarantineError::Changed(_)));
    assert_eq!(
        fs::read(precious.join("work.txt")).expect("read"),
        b"important"
    );
    assert!(
        fs::symlink_metadata(&src)
            .expect("meta")
            .file_type()
            .is_symlink()
    );
}

#[test]
fn symlinked_parent_path_is_refused() {
    let f = fx();
    let src = f.home.join(".claude/cache");
    let (id, pid) = ids(&src);
    fs::rename(f.home.join(".claude"), f.home.join("real-claude")).expect("rename");
    std::os::unix::fs::symlink(f.home.join("real-claude"), f.home.join(".claude"))
        .expect("symlink");
    // The parent path now ends in a symlink: opened with O_NOFOLLOW, so refused.
    let err = f
        .store
        .move_in(&src, &id, &pid, &f.store.slot_for(1, 6))
        .expect_err("refuse");
    assert!(matches!(err, QuarantineError::Changed(_)), "{err}");
    assert!(f.home.join("real-claude/cache/changelog.md").exists());
}

#[test]
fn missing_source_and_bad_slots_are_refused() {
    let f = fx();
    let src = f.home.join(".claude/cache");
    let (id, pid) = ids(&src);
    let outside = Slot {
        dir: f.home.join("op-1-item-1"),
    };
    assert!(matches!(
        f.store.move_in(&src, &id, &pid, &outside),
        Err(QuarantineError::OutsideStore(_))
    ));
    let badname = Slot {
        dir: f.store.root().join("anything"),
    };
    assert!(matches!(
        f.store.move_in(&src, &id, &pid, &badname),
        Err(QuarantineError::OutsideStore(_))
    ));
    let slot = f.store.slot_for(9, 9);
    fs::create_dir(&slot.dir).expect("mkdir");
    assert!(matches!(
        f.store.move_in(&src, &id, &pid, &slot),
        Err(QuarantineError::Conflict(_))
    ));
    assert!(src.exists());
    fs::remove_dir_all(&src).expect("rm");
    assert!(matches!(
        f.store.move_in(&src, &id, &pid, &f.store.slot_for(9, 10)),
        Err(QuarantineError::Changed(_))
    ));
}

#[test]
fn restore_never_overwrites_and_reports_missing_parent() {
    let f = fx();
    let src = f.home.join(".claude/cache");
    let (id, pid) = ids(&src);
    let slot = f.store.slot_for(3, 1);
    f.store.move_in(&src, &id, &pid, &slot).expect("move");

    fs::create_dir(&src).expect("recreated by the tool");
    fs::write(src.join("fresh.md"), b"new").expect("write");
    let err = f.store.restore(&slot, &id, &src).expect_err("conflict");
    assert!(matches!(err, QuarantineError::Conflict(_)));
    assert_eq!(
        fs::read(src.join("fresh.md")).expect("read"),
        b"new",
        "nothing overwritten"
    );
    assert!(slot.payload().exists(), "payload still quarantined");

    // Restore alongside under another name works.
    let alt = f.home.join(".claude/cache.restored");
    f.store.restore(&slot, &id, &alt).expect("alongside");
    assert!(alt.join("changelog.md").exists());

    let slot2 = f.store.slot_for(3, 2);
    let file = f.home.join(".claude/cache/fresh.md");
    let (fid, fpid) = ids(&file);
    f.store.move_in(&file, &fid, &fpid, &slot2).expect("move");
    fs::remove_dir_all(f.home.join(".claude/cache")).expect("rm");
    assert!(matches!(
        f.store.restore(&slot2, &fid, &file),
        Err(QuarantineError::ParentMissing(_))
    ));
}

#[test]
fn purge_is_confined_and_does_not_follow_links() {
    let f = fx();
    let outside = f.home.join("outside");
    fs::create_dir(&outside).expect("mkdir");
    fs::write(outside.join("keep.txt"), b"keep").expect("write");
    let src = f.home.join(".claude/cache");
    std::os::unix::fs::symlink(&outside, src.join("link-out")).expect("symlink");
    let (id, pid) = ids(&src);
    let slot = f.store.slot_for(4, 1);
    f.store.move_in(&src, &id, &pid, &slot).expect("move");

    let wrong = identity(&outside).expect("id");
    assert!(matches!(
        f.store.purge(&slot, &wrong),
        Err(QuarantineError::Changed(_))
    ));
    assert!(matches!(
        f.store.purge(
            &Slot {
                dir: f.home.clone()
            },
            &id
        ),
        Err(QuarantineError::OutsideStore(_))
    ));

    f.store.purge(&slot, &id).expect("purge");
    assert!(!slot.dir.exists());
    assert_eq!(
        fs::read(outside.join("keep.txt")).expect("read"),
        b"keep",
        "link target untouched"
    );
}

#[test]
fn inspect_reports_both_sides() {
    let f = fx();
    let src = f.home.join(".claude/cache");
    let (id, pid) = ids(&src);
    let slot = f.store.slot_for(5, 1);
    let (o, p) = f.store.inspect(&slot, &src).expect("inspect");
    assert!(o.is_some() && p.is_none());
    f.store.move_in(&src, &id, &pid, &slot).expect("move");
    let (o, p) = f.store.inspect(&slot, &src).expect("inspect");
    assert!(o.is_none() && p.is_some_and(|p| p.same_object(&id)));
}
