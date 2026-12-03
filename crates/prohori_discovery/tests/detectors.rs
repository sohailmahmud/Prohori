//! Detector tests against synthetic fake home directories. No real user data.

// Most tests simulate a Unix home or need the quarantine store, so they run on
// Unix hosts only; on Windows their shared helpers are legitimately unused.
#![cfg_attr(windows, allow(dead_code, unused_imports))]

use std::fs;
use std::path::{Path, PathBuf};

use prohori_core::{Classification, Confidence, Resource};
use prohori_discovery::{DetectContext, DetectedApplication, discover};
use prohori_platform::{Environment, TargetOs};

fn touch(p: &Path) {
    fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
    fs::write(p, b"x").expect("write");
}
fn mkdir(p: &Path) {
    fs::create_dir_all(p).expect("mkdir");
}

fn linux(home: &Path) -> Environment {
    Environment::new(TargetOs::Linux).with_var("HOME", home.as_os_str())
}

fn app<'a>(apps: &'a [DetectedApplication], id: &str) -> &'a DetectedApplication {
    apps.iter()
        .find(|a| a.detector_id == id)
        .unwrap_or_else(|| panic!("{id} not detected"))
}

fn class_of(a: &DetectedApplication, path: &Path) -> Classification {
    resource(a, path).classification
}

fn resource<'a>(a: &'a DetectedApplication, path: &Path) -> &'a Resource {
    a.resources
        .iter()
        .find(|r| r.path == path)
        .unwrap_or_else(|| panic!("no resource {}", path.display()))
}

#[test]
fn nothing_installed_detects_nothing() {
    let home = tempfile::tempdir().expect("tempdir");
    assert!(discover(&DetectContext::new(linux(home.path()))).is_empty());
}

#[test]
fn missing_home_detects_nothing() {
    assert!(discover(&DetectContext::new(Environment::new(TargetOs::Linux))).is_empty());
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn claude_code_layout_is_classified_from_docs() {
    let t = tempfile::tempdir().expect("tempdir");
    let h = t.path();
    let c = h.join(".claude");
    touch(&c.join(".credentials.json"));
    touch(&c.join("settings.json"));
    touch(&c.join("projects/-home-u-app/abc.jsonl"));
    touch(&c.join("history.jsonl"));
    touch(&c.join("debug/s.txt"));
    touch(&c.join("cache/changelog.md"));
    touch(&c.join("statsig/x"));
    touch(&c.join("mystery-dir/thing"));
    touch(&h.join(".claude.json"));
    mkdir(&h.join(".local/share/claude/versions/2.1.300"));
    mkdir(&h.join(".local/share/claude/versions/2.1.301"));

    let apps = discover(&DetectContext::new(linux(h)));
    let a = app(&apps, "anthropic.claude-code");
    assert_eq!(a.confidence, Confidence::High);
    assert_eq!(a.app_versions, ["2.1.300", "2.1.301"]);
    assert_eq!(
        class_of(a, &c.join(".credentials.json")),
        Classification::Protected
    );
    assert_eq!(
        class_of(a, &c.join("settings.json")),
        Classification::Protected
    );
    assert_eq!(class_of(a, &c.join("projects")), Classification::Protected);
    assert_eq!(
        class_of(a, &c.join("history.jsonl")),
        Classification::Protected
    );
    assert_eq!(
        class_of(a, &h.join(".claude.json")),
        Classification::Protected
    );
    assert_eq!(
        class_of(a, &c.join("debug")),
        Classification::ReviewRequired
    );
    assert_eq!(
        class_of(a, &c.join("statsig")),
        Classification::ReviewRequired
    );
    assert_eq!(
        class_of(a, &c.join("cache")),
        Classification::VerifiedDisposable
    );
    assert_eq!(class_of(a, &c.join("mystery-dir")), Classification::Unknown);
    assert_eq!(
        class_of(a, &h.join(".local/share/claude/versions")),
        Classification::ReviewRequired
    );
    // Every documented classification cites its source.
    for r in &a.resources {
        if r.classification != Classification::Unknown {
            assert!(
                r.evidence.source_url.is_some(),
                "{} lacks a source",
                r.path.display()
            );
        }
    }
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn claude_config_dir_override_is_honoured() {
    let t = tempfile::tempdir().expect("tempdir");
    let h = t.path().join("home");
    let custom = t.path().join("work-claude");
    touch(&custom.join("settings.json"));
    touch(&custom.join(".claude.json"));
    touch(&h.join(".claude/settings.json")); // default dir exists but is inactive
    let env = linux(&h).with_var("CLAUDE_CONFIG_DIR", custom.as_os_str());
    let apps = discover(&DetectContext::new(env));
    let a = app(&apps, "anthropic.claude-code");
    assert_eq!(
        class_of(a, &custom.join(".claude.json")),
        Classification::Protected
    );
    assert!(
        a.resources
            .iter()
            .all(|r| !r.path.starts_with(h.join(".claude")))
    );
    assert!(a.notes.iter().any(|n| n.contains("CLAUDE_CONFIG_DIR")));
}

#[cfg(unix)]
#[test]
fn links_are_never_followed() {
    let t = tempfile::tempdir().expect("tempdir");
    let h = t.path().join("home");
    let elsewhere = t.path().join("dotfiles/claude");
    touch(&elsewhere.join("settings.json"));
    mkdir(&h);
    std::os::unix::fs::symlink(&elsewhere, h.join(".claude")).expect("symlink");
    let apps = discover(&DetectContext::new(linux(&h)));
    let a = app(&apps, "anthropic.claude-code");
    assert!(matches!(
        a.locations[0].status,
        prohori_discovery::LocationStatus::NotInspected(_)
    ));
    assert_eq!(a.resources.len(), 1);
    assert_eq!(a.resources[0].classification, Classification::Unknown);

    // A documented-disposable name that is actually a link is not disposable.
    let h2 = t.path().join("home2");
    mkdir(&h2.join(".claude"));
    std::os::unix::fs::symlink(t.path(), h2.join(".claude/cache")).expect("symlink");
    let apps = discover(&DetectContext::new(linux(&h2)));
    let a = app(&apps, "anthropic.claude-code");
    assert_eq!(
        class_of(a, &h2.join(".claude/cache")),
        Classification::Unknown
    );
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn unexpected_type_for_documented_name_is_unknown() {
    let t = tempfile::tempdir().expect("tempdir");
    let h = t.path();
    touch(&h.join(".claude/cache")); // a file where a directory is documented
    let apps = discover(&DetectContext::new(linux(h)));
    assert_eq!(
        class_of(
            app(&apps, "anthropic.claude-code"),
            &h.join(".claude/cache")
        ),
        Classification::Unknown
    );
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn codex_layout_and_overrides() {
    let t = tempfile::tempdir().expect("tempdir");
    let h = t.path().join("home");
    let x = h.join(".codex");
    touch(&x.join("auth.json"));
    touch(&x.join("config.toml"));
    touch(&x.join("deep-review.config.toml"));
    touch(&x.join("sessions/2026/11/29/r.jsonl"));
    touch(&x.join("history.jsonl"));
    touch(&x.join("packages/standalone/meta"));
    touch(&x.join("log/codex-tui.log"));
    touch(&x.join("state_5.sqlite"));
    let apps = discover(&DetectContext::new(linux(&h)));
    let a = app(&apps, "openai.codex-cli");
    assert_eq!(class_of(a, &x.join("auth.json")), Classification::Protected);
    assert_eq!(
        class_of(a, &x.join("deep-review.config.toml")),
        Classification::Protected
    );
    assert_eq!(class_of(a, &x.join("sessions")), Classification::Protected);
    assert_eq!(
        class_of(a, &x.join("packages")),
        Classification::ReviewRequired
    );
    assert_eq!(
        class_of(a, &x.join("log")),
        Classification::Unknown,
        "log dir is undocumented"
    );
    assert!(
        a.resources
            .iter()
            .all(|r| r.classification != Classification::VerifiedDisposable)
    );

    let custom = t.path().join("codex-home");
    touch(&custom.join("config.toml"));
    let apps = discover(&DetectContext::new(
        linux(&h).with_var("CODEX_HOME", custom.as_os_str()),
    ));
    let a = app(&apps, "openai.codex-cli");
    assert!(a.resources.iter().all(|r| r.path.starts_with(&custom)));
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn cursor_uses_platform_config_dir_and_never_marks_disposable() {
    let t = tempfile::tempdir().expect("tempdir");
    let h = t.path();
    let ud = h.join(".config/Cursor");
    touch(&ud.join("User/globalStorage/state.vscdb"));
    touch(&ud.join("Cache/data_0"));
    touch(&ud.join("logs/main.log"));
    touch(&h.join(".cursor/projects/p/agent-transcripts/t.txt"));
    mkdir(&h.join(".cursor/extensions"));
    let apps = discover(&DetectContext::new(linux(h)));
    let a = app(&apps, "anysphere.cursor");
    assert_eq!(a.confidence, Confidence::Medium);
    assert_eq!(class_of(a, &ud.join("User")), Classification::Protected);
    assert_eq!(
        class_of(a, &ud.join("Cache")),
        Classification::Unknown,
        "a folder named Cache is not evidence"
    );
    assert_eq!(class_of(a, &ud.join("logs")), Classification::Unknown);
    assert_eq!(
        class_of(a, &h.join(".cursor/projects")),
        Classification::Protected
    );
    assert_eq!(
        class_of(a, &h.join(".cursor/extensions")),
        Classification::Unknown
    );
}

#[test]
fn macos_and_windows_paths_resolve_per_platform() {
    let t = tempfile::tempdir().expect("tempdir");
    let h = t.path();
    // A simulated macOS home needs a Unix-absolute path, like the Windows
    // case below needs a Windows host.
    if cfg!(unix) {
        touch(&h.join("Library/Application Support/Cursor/User/settings.json"));
        let env = Environment::new(TargetOs::MacOs).with_var("HOME", h.as_os_str());
        let apps = discover(&DetectContext::new(env));
        let a = app(&apps, "anysphere.cursor");
        assert_eq!(
            class_of(a, &h.join("Library/Application Support/Cursor/User")),
            Classification::Protected
        );
    }

    // Windows variables pointing into the temp dir. Paths are validated for the
    // target OS, so build a Windows-looking absolute path only on Windows hosts.
    if cfg!(windows) {
        let roaming: PathBuf = h.join("AppData/Roaming");
        touch(&roaming.join("Cursor/User/settings.json"));
        let env = Environment::new(TargetOs::Windows)
            .with_var("USERPROFILE", h.as_os_str())
            .with_var("APPDATA", roaming.as_os_str());
        let apps = discover(&DetectContext::new(env));
        assert_eq!(
            class_of(app(&apps, "anysphere.cursor"), &roaming.join("Cursor/User")),
            Classification::Protected
        );
    }
}

#[test]
fn detection_is_deterministic_and_side_effect_free() {
    let t = tempfile::tempdir().expect("tempdir");
    let h = t.path();
    touch(&h.join(".claude/settings.json"));
    touch(&h.join(".codex/config.toml"));
    touch(&h.join(".config/Cursor/User/x"));
    let snapshot = || {
        let mut v: Vec<_> = walk(h);
        v.sort();
        v
    };
    let before = snapshot();
    let a = discover(&DetectContext::new(linux(h)));
    let b = discover(&DetectContext::new(linux(h)));
    assert_eq!(snapshot(), before);
    let paths = |apps: &[DetectedApplication]| -> Vec<_> {
        apps.iter()
            .flat_map(|x| {
                x.resources
                    .iter()
                    .map(|r| (r.path.clone(), r.classification))
            })
            .collect()
    };
    assert_eq!(paths(&a), paths(&b));
}

fn walk(p: &Path) -> Vec<(PathBuf, u64)> {
    let mut out = vec![];
    for e in fs::read_dir(p).expect("read_dir").flatten() {
        let md = e.metadata().expect("meta");
        out.push((e.path(), md.len()));
        if md.is_dir() {
            out.extend(walk(&e.path()));
        }
    }
    out
}

/// Real Windows environment over temporary folders (runs on Windows hosts).
#[cfg(windows)]
#[test]
fn windows_home_layout_is_detected_and_classified() {
    let t = tempfile::tempdir().expect("tempdir");
    let h = t.path().join("home");
    touch(&h.join(".claude").join("settings.json"));
    touch(&h.join(".claude").join("cache").join("changelog.md"));
    touch(&h.join(".codex").join("auth.json"));
    let env = Environment::new(TargetOs::Windows).with_var("USERPROFILE", h.as_os_str());
    let apps = discover(&DetectContext::new(env));
    let claude = app(&apps, "anthropic.claude-code");
    assert_eq!(
        class_of(claude, &h.join(".claude").join("cache")),
        Classification::VerifiedDisposable
    );
    assert_eq!(
        class_of(claude, &h.join(".claude").join("settings.json")),
        Classification::Protected
    );
    let codex = app(&apps, "openai.codex-cli");
    assert_eq!(
        class_of(codex, &h.join(".codex").join("auth.json")),
        Classification::Protected
    );
}
