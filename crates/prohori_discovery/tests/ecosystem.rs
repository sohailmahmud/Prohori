//! Phase 4 detectors against a synthetic fake home. No real user data.

// Most tests simulate a Unix home or need the quarantine store, so they run on
// Unix hosts only; on Windows their shared helpers are legitimately unused.
#![cfg_attr(windows, allow(dead_code, unused_imports))]

use std::fs;
use std::path::{Path, PathBuf};

use prohori_classifier::{Policy, enforce, offerable};
use prohori_core::{Classification as C, EvidenceKind, Resource, ResourceCategory, RiskLevel};
use prohori_discovery::{DetectContext, DetectedApplication, LocationStatus, discover};
use prohori_platform::{Environment, TargetOs};

fn touch(p: &Path) {
    fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
    fs::write(p, b"x").expect("write");
}

fn home() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().expect("tempdir");
    let h = fs::canonicalize(t.path()).expect("canon").join("home");
    fs::create_dir_all(&h).expect("mkdir");
    (t, h)
}

fn env(h: &Path) -> Environment {
    Environment::new(TargetOs::Linux).with_var("HOME", h.as_os_str())
}

fn run(e: Environment) -> Vec<DetectedApplication> {
    discover(&DetectContext::new(e))
}

fn app<'a>(apps: &'a [DetectedApplication], id: &str) -> &'a DetectedApplication {
    apps.iter()
        .find(|a| a.detector_id == id)
        .unwrap_or_else(|| panic!("{id} not detected"))
}

fn res<'a>(a: &'a DetectedApplication, p: &Path) -> &'a Resource {
    a.resources
        .iter()
        .find(|r| r.path == p)
        .unwrap_or_else(|| panic!("no resource {}", p.display()))
}

fn final_res(a: &DetectedApplication, p: &Path) -> Resource {
    enforce(res(a, p).clone(), &Policy::default())
}

/// Populate every Phase 4 tool's layout.
fn populate(h: &Path) {
    touch(&h.join(".npm/_cacache/content-v2/sha512/ab/cd"));
    touch(&h.join(".npm/_logs/debug.log"));
    touch(&h.join(".yarn/berry/cache/pkg.zip"));
    touch(&h.join(".pub-cache/hosted/pub.dev/http-1.2.0/lib/http.dart"));
    touch(&h.join(".pub-cache/git/repo-abc/README"));
    touch(&h.join(".pub-cache/bin/fvm"));
    touch(&h.join(".pub-cache/global_packages/fvm/pubspec.lock"));
    touch(&h.join(".gradle/caches/modules-2/a.jar"));
    touch(&h.join(".gradle/wrapper/dists/gradle-8.10-bin/x.zip"));
    touch(&h.join(".gradle/daemon/8.10/daemon.log"));
    touch(&h.join(".gradle/jdks/jdk-21/release"));
    touch(&h.join(".gradle/gradle.properties"));
    touch(&h.join(".gradle/init.d/my.gradle"));
    touch(&h.join(".android/avd/Pixel.avd/config.ini"));
    touch(&h.join(".android/adbkey"));
    touch(&h.join(".config/Google/AndroidStudio2025.1/options/ui.xml"));
    touch(&h.join(".config/Google/Chrome/Default/Cookies"));
    touch(&h.join(".local/share/Google/AndroidStudio2025.1/plugin/x.jar"));
    touch(&h.join(".cache/Google/AndroidStudio2025.1/caches/index"));
    touch(&h.join(".ollama/models/blobs/sha256-1"));
    touch(&h.join(".ollama/id_ed25519"));
    touch(&h.join(".lmstudio/models/org/model.gguf"));
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn npm_cache_is_the_only_verified_disposable_node_item() {
    let (_t, h) = home();
    populate(&h);
    let apps = run(env(&h));
    let npm = app(&apps, "npm.cli");
    let cacache = final_res(npm, &h.join(".npm/_cacache"));
    assert_eq!(cacache.classification, C::VerifiedDisposable);
    assert!(offerable(&cacache));
    assert_eq!(res(npm, &h.join(".npm/_logs")).classification, C::Unknown);

    let yarn = app(&apps, "yarnpkg.berry");
    assert!(
        yarn.resources
            .iter()
            .all(|r| r.classification == C::Unknown)
    );
    assert!(
        !apps.iter().any(|a| a.detector_id == "pnpm.cli"),
        "pnpm only via PNPM_HOME"
    );
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn pnpm_store_is_never_offered() {
    let (_t, h) = home();
    let pnpm_home = h.join(".local/share/pnpm");
    touch(&pnpm_home.join("store/v10/files/00/abc"));
    let apps = run(env(&h).with_var("PNPM_HOME", pnpm_home.as_os_str()));
    let r = final_res(app(&apps, "pnpm.cli"), &pnpm_home.join("store/v10"));
    assert_eq!(
        (r.classification, r.risk),
        (C::ReviewRequired, RiskLevel::Medium)
    );
    assert!(!offerable(&r));
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn pub_cache_downloads_are_low_risk_review_and_tools_protected() {
    let (_t, h) = home();
    populate(&h);
    let apps = run(env(&h));
    let d = app(&apps, "dart.pub-cache");
    let hosted = final_res(d, &h.join(".pub-cache/hosted"));
    assert_eq!(
        (hosted.classification, hosted.risk),
        (C::ReviewRequired, RiskLevel::Low)
    );
    assert!(offerable(&hosted));
    assert_eq!(
        res(d, &h.join(".pub-cache/bin")).classification,
        C::Protected
    );
    assert_eq!(
        res(d, &h.join(".pub-cache/global_packages")).classification,
        C::Protected
    );

    // A package shipping a test certificate makes the folder higher risk (not offered).
    touch(&h.join(".pub-cache/hosted/pub.dev/grpc-4.0.0/test/data/server.pem"));
    let apps = run(env(&h));
    let hosted = final_res(app(&apps, "dart.pub-cache"), &h.join(".pub-cache/hosted"));
    assert_eq!(hosted.risk, RiskLevel::Medium);
    assert!(!offerable(&hosted));
}

#[test]
fn override_pointing_at_home_is_refused() {
    let (_t, h) = home();
    // The user's own folders that share names with tool subfolders.
    touch(&h.join("git/my-project/main.rs"));
    touch(&h.join("hosted/site/index.html"));
    touch(&h.join("cache/notes.txt"));
    for (var, id) in [
        ("PUB_CACHE", "dart.pub-cache"),
        ("CLAUDE_CONFIG_DIR", "anthropic.claude-code"),
        ("GRADLE_USER_HOME", "gradle.user-home"),
        ("CODEX_HOME", "openai.codex-cli"),
    ] {
        for value in [
            h.clone(),
            h.join("."),
            h.parent().expect("parent").to_path_buf(),
        ] {
            let apps = run(env(&h).with_var(var, value.as_os_str()));
            if let Some(a) = apps.iter().find(|a| a.detector_id == id) {
                assert!(
                    a.resources
                        .iter()
                        .all(|r| !r.path.starts_with(&h) || r.path.starts_with(h.join(".local"))),
                    "{var}={}: home children were classified: {:?}",
                    value.display(),
                    a.resources.iter().map(|r| &r.path).collect::<Vec<_>>()
                );
                assert!(
                    a.locations
                        .iter()
                        .any(|l| matches!(l.status, LocationStatus::NotInspected(_)))
                );
            }
        }
    }
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn gradle_classification() {
    let (_t, h) = home();
    populate(&h);
    let apps = run(env(&h));
    let g = app(&apps, "gradle.user-home");
    for (name, class, risk) in [
        ("caches", C::ReviewRequired, RiskLevel::Low),
        ("wrapper", C::ReviewRequired, RiskLevel::Low),
        ("daemon", C::ReviewRequired, RiskLevel::Medium),
        ("jdks", C::ReviewRequired, RiskLevel::Medium),
        ("gradle.properties", C::Protected, RiskLevel::Critical),
        ("init.d", C::Protected, RiskLevel::High),
    ] {
        let r = final_res(g, &h.join(".gradle").join(name));
        assert_eq!((r.classification, r.risk), (class, risk), "{name}");
    }

    let custom = h.join("build-cache/gradle");
    touch(&custom.join("caches/x"));
    let apps = run(env(&h).with_var("GRADLE_USER_HOME", custom.as_os_str()));
    assert!(
        app(&apps, "gradle.user-home")
            .resources
            .iter()
            .all(|r| r.path.starts_with(&custom))
    );
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn android_protects_emulators_keys_and_sdk_and_ignores_other_google_apps() {
    let (_t, h) = home();
    populate(&h);
    let sdk = h.join("Android/Sdk");
    touch(&sdk.join("platforms/android-35/android.jar"));
    let apps = run(env(&h).with_var("ANDROID_HOME", sdk.as_os_str()));
    let a = app(&apps, "google.android");
    assert_eq!(res(a, &h.join(".android/avd")).classification, C::Protected);
    assert_eq!(
        final_res(a, &h.join(".android/adbkey")).classification,
        C::Protected
    );
    assert_eq!(res(a, &sdk.join("platforms")).classification, C::Protected);
    assert_eq!(
        res(a, &h.join(".config/Google/AndroidStudio2025.1")).classification,
        C::Protected
    );
    assert_eq!(
        res(a, &h.join(".local/share/Google/AndroidStudio2025.1")).classification,
        C::Protected
    );
    let sys = final_res(a, &h.join(".cache/Google/AndroidStudio2025.1"));
    assert_eq!(
        (sys.classification, sys.risk),
        (C::ReviewRequired, RiskLevel::Medium)
    );
    assert!(
        a.resources
            .iter()
            .all(|r| !r.path.to_string_lossy().contains("Chrome")),
        "other Google apps are not attributed to Android Studio"
    );
    assert_eq!(a.app_versions, ["2025.1"]);
    assert!(
        a.resources
            .iter()
            .all(|r| !offerable(&enforce(r.clone(), &Policy::default())))
    );

    let apps = run(env(&h));
    assert!(
        app(&apps, "google.android")
            .notes
            .iter()
            .any(|n| n.contains("ANDROID_HOME"))
    );
}

// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn local_models_are_protected_inventory() {
    let (_t, h) = home();
    populate(&h);
    let custom = h.join("models-disk");
    touch(&custom.join("blobs/sha256-2"));
    let apps = run(env(&h).with_var("OLLAMA_MODELS", custom.as_os_str()));
    let o = app(&apps, "ollama");
    let m = res(o, &h.join(".ollama/models"));
    assert_eq!(
        (m.classification, m.category),
        (C::Protected, ResourceCategory::AiModels)
    );
    assert_eq!(
        final_res(o, &h.join(".ollama/id_ed25519")).classification,
        C::Protected
    );
    assert_eq!(res(o, &custom.join("blobs")).classification, C::Protected);

    let l = app(&apps, "lmstudio");
    assert_eq!(
        res(l, &h.join(".lmstudio/models")).classification,
        C::Protected
    );
    assert_eq!(l.confidence, prohori_core::Confidence::Low);
}

/// Across every detector: anything offerable after the classifier rests on
/// high-confidence official documentation with a cited source, and nothing in
/// a credentials, AI-session, AI-model or user-content category is offerable.
// Simulates a Linux home over real files; a Windows path is never absolute under Linux rules.
#[cfg(unix)]
#[test]
fn global_offer_invariants() {
    let (_t, h) = home();
    populate(&h);
    touch(&h.join(".claude/cache/changelog.md"));
    touch(&h.join(".claude/debug/s.txt"));
    touch(&h.join(".codex/auth.json"));
    let apps = run(env(&h));
    assert!(apps.len() >= 8);
    let mut offered = 0;
    for a in &apps {
        for r in &a.resources {
            let f = enforce(r.clone(), &Policy::default());
            if offerable(&f) {
                offered += 1;
                assert_eq!(
                    f.evidence.kind,
                    EvidenceKind::OfficialDocumentation,
                    "{}",
                    f.path.display()
                );
                assert!(f.evidence.source_url.is_some());
                assert!(
                    !matches!(
                        f.category,
                        ResourceCategory::Credentials
                            | ResourceCategory::AiSessions
                            | ResourceCategory::AiModels
                            | ResourceCategory::UserContent
                    ),
                    "{} {:?}",
                    f.path.display(),
                    f.category
                );
            }
        }
    }
    assert!(offered > 0);
}

/// Real Windows environment over temporary folders (runs on Windows hosts):
/// npm's cache lives under %LOCALAPPDATA%, Gradle's under %USERPROFILE%.
#[cfg(windows)]
#[test]
fn windows_npm_and_gradle_locations_are_detected() {
    let t = tempfile::tempdir().expect("tempdir");
    let h = t.path().join("home");
    let local = t.path().join("local");
    let cacache = local.join("npm-cache").join("_cacache");
    fs::create_dir_all(cacache.join("index-v5")).expect("mkdir");
    fs::write(cacache.join("index-v5").join("x"), b"x").expect("write");
    let gradle = h.join(".gradle");
    fs::create_dir_all(gradle.join("caches")).expect("mkdir");
    fs::write(gradle.join("gradle.properties"), b"x").expect("write");
    let env = Environment::new(TargetOs::Windows)
        .with_var("USERPROFILE", h.as_os_str())
        .with_var("LOCALAPPDATA", local.as_os_str());
    let apps = run(env);
    assert_eq!(
        res(app(&apps, "npm.cli"), &cacache).classification,
        C::VerifiedDisposable
    );
    assert_eq!(
        res(
            app(&apps, "gradle.user-home"),
            &gradle.join("gradle.properties")
        )
        .classification,
        C::Protected
    );
}
