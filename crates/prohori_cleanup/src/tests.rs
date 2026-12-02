//! Planner tests on synthetic fake homes with a scripted process probe.

// Most tests simulate a Unix home or need the quarantine store, so they run on
// Unix hosts only; on Windows their shared helpers are legitimately unused.
#![cfg_attr(windows, allow(dead_code, unused_imports))]

use std::fs;

use std::time::Instant;

use prohori_classifier::Policy;
use prohori_core::Classification;
use prohori_discovery::DetectContext;
use prohori_platform::process::{FixedProcessProbe, ProcessCheck};
use prohori_platform::{Environment, TargetOs};
use prohori_quarantine::QuarantineStore;

use super::*;

struct Fx {
    t: tempfile::TempDir,
    ctx: DetectContext,
    store: QuarantineStore,
}

impl Fx {
    fn home(&self) -> std::path::PathBuf {
        fs::canonicalize(self.t.path()).expect("canon").join("home")
    }
}

fn fx() -> Fx {
    let t = tempfile::tempdir().expect("tempdir");
    let home = fs::canonicalize(t.path()).expect("canon").join("home");
    let w = |rel: &str, n: usize| {
        let p = home.join(rel);
        fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        fs::write(p, vec![1u8; n]).expect("write");
    };
    w(".claude/cache/changelog.md", 300); // verified disposable
    w(".claude/debug/s.txt", 700); // review, low risk
    w(".claude/projects/p/s.jsonl", 5000); // protected
    w(".claude/sessions/1.json", 10); // review, high risk -> not offered
    w(".claude/mystery/x", 5); // unknown
    let ctx =
        DetectContext::new(Environment::new(TargetOs::Linux).with_var("HOME", home.as_os_str()));
    let store = QuarantineStore::open(&t.path().join("data/quarantine")).expect("store");
    Fx { t, ctx, store }
}

fn planner<'a>(f: &'a Fx, probe: &'a FixedProcessProbe) -> Planner<'a> {
    Planner {
        ctx: &f.ctx,
        probe,
        store_device: Some(f.store.device()),
        policy: Policy::default(),
    }
}

const IDLE: FixedProcessProbe = FixedProcessProbe(ProcessCheck::NotRunning);

fn by_name<'a>(p: &'a Preview, name: &str) -> &'a Candidate {
    p.candidates
        .iter()
        .find(|c| c.resource.path.file_name().is_some_and(|n| n == name))
        .unwrap_or_else(|| panic!("{name} not offered"))
}

// Needs the quarantine store, which Windows does not support yet (see PLATFORM_SUPPORT).
#[cfg(unix)]
#[test]
fn only_disposable_and_low_risk_review_are_offered() {
    let f = fx();
    let p = planner(&f, &IDLE).preview(1);
    let names: Vec<_> = p
        .candidates
        .iter()
        .map(|c| {
            c.resource
                .path
                .file_name()
                .expect("name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert!(names.contains(&"cache".to_owned()));
    assert!(names.contains(&"debug".to_owned()));
    for forbidden in ["projects", "sessions", "mystery", "settings.json"] {
        assert!(
            !names.contains(&forbidden.to_owned()),
            "{forbidden} must not be offered"
        );
    }
    for c in &p.candidates {
        assert!(matches!(
            c.resource.classification,
            Classification::VerifiedDisposable | Classification::ReviewRequired
        ));
    }
    assert!(
        p.not_offered.protected >= 1
            && p.not_offered.unknown >= 1
            && p.not_offered.high_risk_review >= 1
    );

    let cache = by_name(&p, "cache");
    assert!(
        cache.selected_by_default && !cache.requires_acknowledgement && cache.blockers.is_empty()
    );
    let fp = cache.fingerprint.expect("fingerprint");
    assert_eq!((fp.logical_bytes, fp.file_count), (300, 1));
    let debug = by_name(&p, "debug");
    assert!(!debug.selected_by_default && debug.requires_acknowledgement);
}

// Needs the quarantine store, which Windows does not support yet (see PLATFORM_SUPPORT).
#[cfg(unix)]
#[test]
fn running_tool_or_unknown_process_state_blocks_everything() {
    let f = fx();
    let running = FixedProcessProbe(ProcessCheck::Running(vec!["claude (pid 7)".into()]));
    let p = planner(&f, &running).preview(1);
    assert!(
        p.candidates
            .iter()
            .all(|c| c.is_blocked() && !c.selected_by_default)
    );
    let unavailable = FixedProcessProbe(ProcessCheck::Unavailable("no /proc".into()));
    let p = planner(&f, &unavailable).preview(1);
    assert!(p.candidates.iter().all(Candidate::is_blocked));
}

// Needs the quarantine store, which Windows does not support yet (see PLATFORM_SUPPORT).
#[cfg(unix)]
#[test]
fn different_volume_blocks() {
    let f = fx();
    let pl = Planner {
        store_device: Some(u64::MAX),
        ..planner(&f, &IDLE)
    };
    let p = pl.preview(1);
    assert!(
        p.candidates
            .iter()
            .all(|c| c.blockers.contains(&Blocker::DifferentVolume))
    );
    let pl = Planner {
        store_device: None,
        ..planner(&f, &IDLE)
    };
    assert!(pl.preview(1).candidates.iter().all(Candidate::is_blocked));
}

// Unix-only: relies on Unix symlinks and permission bits.
#[cfg(unix)]
#[test]
fn review_folder_with_links_is_blocked() {
    let f = fx();
    std::os::unix::fs::symlink("/etc", f.home().join(".claude/debug/link")).expect("symlink");
    let p = planner(&f, &IDLE).preview(1);
    let debug = by_name(&p, "debug");
    assert!(debug.is_blocked());
}

fn approval(p: &Preview, items: &[u32], ack: &[u32]) -> Approval {
    Approval {
        preview_id: p.id,
        items: items.to_vec(),
        acknowledged: ack.to_vec(),
        understands_quarantine_is_not_backup: true,
    }
}

// Needs the quarantine store, which Windows does not support yet (see PLATFORM_SUPPORT).
#[cfg(unix)]
#[test]
fn approval_rules() {
    let f = fx();
    let p = planner(&f, &IDLE).preview(42);
    let cache = by_name(&p, "cache").id;
    let debug = by_name(&p, "debug").id;
    let now = Instant::now();

    assert_eq!(
        validate_approval(&p, &approval(&p, &[cache], &[]), now)
            .expect("ok")
            .len(),
        1
    );
    assert_eq!(
        validate_approval(&p, &approval(&p, &[debug], &[]), now).expect_err("must fail"),
        ApprovalError::NeedsAcknowledgement(debug)
    );
    assert_eq!(
        validate_approval(&p, &approval(&p, &[cache, debug], &[debug]), now)
            .expect("ok")
            .len(),
        2
    );
    assert_eq!(
        validate_approval(&p, &approval(&p, &[], &[]), now).expect_err("must fail"),
        ApprovalError::Empty
    );
    assert_eq!(
        validate_approval(&p, &approval(&p, &[cache, cache], &[]), now).expect_err("must fail"),
        ApprovalError::Duplicate(cache)
    );
    assert_eq!(
        validate_approval(&p, &approval(&p, &[999], &[]), now).expect_err("must fail"),
        ApprovalError::UnknownItem(999)
    );
    let mut a = approval(&p, &[cache], &[]);
    a.understands_quarantine_is_not_backup = false;
    assert_eq!(
        validate_approval(&p, &a, now).expect_err("must fail"),
        ApprovalError::NotBackupUnacknowledged
    );
    a = approval(&p, &[cache], &[]);
    a.preview_id = 7;
    assert_eq!(
        validate_approval(&p, &a, now).expect_err("must fail"),
        ApprovalError::WrongPreview
    );
    assert_eq!(
        validate_approval(
            &p,
            &approval(&p, &[cache], &[]),
            now + PREVIEW_TTL + Duration::from_secs(1)
        )
        .expect_err("must fail"),
        ApprovalError::Expired
    );

    let running = FixedProcessProbe(ProcessCheck::Running(vec!["claude".into()]));
    let blocked = planner(&f, &running).preview(43);
    let bc = by_name(&blocked, "cache").id;
    assert_eq!(
        validate_approval(&blocked, &approval(&blocked, &[bc], &[]), now).expect_err("must fail"),
        ApprovalError::Blocked(bc)
    );
}

// Needs the quarantine store, which Windows does not support yet (see PLATFORM_SUPPORT).
#[cfg(unix)]
#[test]
fn revalidation_detects_every_kind_of_change() {
    let f = fx();
    let pl = planner(&f, &IDLE);
    let p = pl.preview(1);
    let cache = by_name(&p, "cache").clone();
    pl.revalidate(&cache).expect("unchanged is valid");

    // Nested content change (directory mtime unchanged, totals differ).
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(f.home().join(".claude/cache/changelog.md"), vec![1u8; 301]).expect("write");
    assert!(
        pl.revalidate(&cache)
            .expect_err("must fail")
            .contains("changed")
    );

    // Tool started after preview.
    let p = pl.preview(2);
    let cache = by_name(&p, "cache").clone();
    let running = FixedProcessProbe(ProcessCheck::Running(vec!["claude (pid 9)".into()]));
    assert!(
        planner(&f, &running)
            .revalidate(&cache)
            .expect_err("must fail")
            .contains("running")
    );

    // Classification changed: a secret appears inside the cache.
    fs::write(f.home().join(".claude/cache/.env"), b"S=1").expect("write");
    assert!(
        pl.revalidate(&cache)
            .expect_err("must fail")
            .contains("classification")
    );
    fs::remove_file(f.home().join(".claude/cache/.env")).expect("rm");

    // Replaced by a different folder with identical content.
    let p = pl.preview(3);
    let cache = by_name(&p, "cache").clone();
    let c = f.home().join(".claude/cache");
    fs::rename(&c, f.home().join("old-cache")).expect("rename");
    fs::create_dir(&c).expect("mkdir");
    fs::write(c.join("changelog.md"), vec![1u8; 301]).expect("write");
    assert!(
        pl.revalidate(&cache)
            .expect_err("must fail")
            .contains("replaced")
    );

    // Gone.
    fs::remove_dir_all(&c).expect("rm");
    assert!(pl.revalidate(&cache).is_err());
}

#[test]
fn planner_source_never_mutates() {
    let src = include_str!("lib.rs");
    for f in [
        "remove_file",
        "remove_dir",
        "fs::rename",
        "fs::write",
        "File::create",
        "OpenOptions",
        "create_dir",
        "move_in",
        "purge(",
    ] {
        assert!(!src.contains(f), "planner contains `{f}`");
    }
}

// Unix-only: relies on Unix symlinks and permission bits.
#[cfg(unix)]
#[test]
fn unwritable_parent_blocks_as_not_movable() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if fs::metadata("/proc/self")
        .map(|m| m.uid() == 0)
        .unwrap_or(false)
    {
        eprintln!("skipped: root bypasses permission bits (run as a normal user)");
        return;
    }
    let f = fx();
    let claude = f.home().join(".claude");
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o555)).expect("chmod");
    let p = planner(&f, &IDLE).preview(1);
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).expect("chmod");
    let cache = by_name(&p, "cache");
    assert!(
        cache
            .blockers
            .iter()
            .any(|b| matches!(b, Blocker::NotMovable(_))),
        "{:?}",
        cache.blockers
    );
    assert!(!cache.selected_by_default);
}
