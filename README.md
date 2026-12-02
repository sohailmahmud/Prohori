# Prohori

**The storage management platform for AI-powered developers.**
*Take control of your developer storage. Clean intelligently. Protect what matters.*

Prohori (প্রহরী, "guard") is an offline-first desktop app that shows developers what is
using their disk: AI coding agents, build systems, dependency caches, containers and local
models. Over time it will help them reclaim space safely, with no guessing about what is
safe to remove.

> **Current status: Phase 6 (release readiness; Linux).** Version 0.1.0 is a release
> candidate for Linux: security review, dependency scan, benchmarks, accessibility checks,
> `.deb` and tarball packages. It is **not released**: a license, signing keys and macOS/Windows
> verification are still open ([release checklist](docs/release/RELEASE_CHECKLIST.md)).
> Prohori scans folders, detects AI
> coding tools (Claude Code, Cursor, Codex) and developer tooling (npm, pnpm, Yarn, Dart/Flutter,
> Gradle, Android SDK & Studio, Ollama, LM Studio), shows Docker's own disk-usage report, and
> classifies what they store with cited evidence. It can move
> *verified-disposable* and *low-risk, explicitly reviewed* items into a quarantine after you
> approve a preview. Every item is re-checked immediately before it moves, and everything can
> be restored. It never deletes unless you delete from quarantine and type `DELETE`.

## Principles

Safety before storage recovery · transparency before automation · local-first, no account,
no telemetry, no network · explicit approval before any destructive operation · unknown data is never cleanup-eligible. The full brief is in
[`docs/product/MASTER_PROMPT.md`](docs/product/MASTER_PROMPT.md).

## Status

| Area | State |
|---|---|
| Flutter desktop shell in a macOS-style design (sidebar, toolbars, sheets; [ADR-0016](docs/decisions/0016-apple-hig-design-language.md)), light/dark following the system | Implemented, tested (Linux); macOS menu bar and title bar not yet built on a Mac |
| Keyboard shortcuts ⌘1–⌘7 / ⌘, (Ctrl on Linux and Windows) | Implemented, tested (Linux) |
| Rust engine ↔ Dart typed bridge (flutter_rust_bridge 2.13.0) | Implemented, tested (Linux) |
| Read-only scanner: streaming, bounded workers, progress, cancellation | Implemented, tested (Linux) |
| Symlink / mount-boundary / hard-link handling | Implemented, tested (Linux) |
| Windows reparse-point handling | Implemented, **not yet verified on Windows** |
| Largest files / folders / top-level breakdown, issues list | Implemented, tested |
| SQLite scan history, migrations, interrupted-scan recovery | Implemented, tested |
| Overview dashboard (measured values only) | Implemented, tested |
| macOS and Windows builds | Scaffolded, **not yet built or verified** |
| Detectors: Claude Code, Cursor, Codex ([evidence](docs/product/DETECTORS.md)) | Implemented, tested (Linux); macOS/Windows paths unit-tested only |
| Classifier safety guards (monotonic, authoritative) | Implemented, tested |
| Applications page; Overview reclaimable / review / protected / unknown | Implemented, tested (Linux) |
| Ecosystem detectors: npm, pnpm, Yarn, Dart/Flutter pub cache, Gradle, Android SDK & Studio, Ollama, LM Studio ([evidence](docs/product/DETECTORS.md#phase-4-developer-ecosystem)) | Implemented, tested (Linux); Windows/macOS paths unit-tested only |
| Docker disk usage via `docker system df` (read-only, on request) | Implemented, tested with fake CLIs; not run against a real Docker here |
| Insights (trends from completed runs), Overview trend, clipboard reports (full or redacted) | Implemented, tested (Linux) |
| User rules: protect, or review-only (never disposable) | Implemented, tested (Linux) |
| Scheduled read-only scans while the app is open (no background service) | Implemented, tested (Linux) |
| Detector SDK | Design only ([DETECTOR_SDK.md](docs/architecture/DETECTOR_SDK.md)) |
| Cleanup preview, one-shot approval, revalidation, quarantine, restore, journal and restart recovery | Implemented, tested (Linux). macOS: compiles, blocked until process check exists. Windows: blocked |
| Security review, OSV dependency scan in CI | Done ([review](docs/security/SECURITY_REVIEW.md)) |
| Benchmarks: scanner and app launch, CPU, memory, network | Measured on Linux ([results](docs/testing/PERFORMANCE.md)); memory on GPU hardware open |
| Accessibility: labels, contrast, keyboard (all pages, both themes) | Tested ([review](docs/testing/ACCESSIBILITY.md)); no screen-reader pass yet |
| Linux `.deb` and tarball, checksums, optional GPG signatures | Built, installed and launched (Linux) |
| macOS/Windows release workflow and signing | Written, **never run** |

## Repository layout

```text
apps/desktop/            Flutter desktop app (UI only; no filesystem mutation)
  lib/app/               app, theme, sidebar shell, menu bar and shortcuts
  lib/data/              ProhoriEngine interface + Rust-backed implementation
  lib/features/          overview, explorer (scan), settings, planned sections
  lib/src/rust/          generated bridge code (do not edit)
  rust_builder/          cargokit plugin that builds crates/prohori_bridge
  test/ integration_test/
crates/
  prohori_core/          contracts: options, progress, reports, errors, cancellation
  prohori_filesystem/    root validation, no-follow metadata, platform adapters
  prohori_platform/      home / XDG / AppData / Library resolution (injectable env)
  prohori_discovery/     detector contract, rule engine, built-in detectors
  prohori_classifier/    authoritative safety guards
  prohori_cleanup/       cleanup preview, approval validation, revalidation (plans only)
  prohori_adapters/      read-only official-CLI adapters (docker system df)
  prohori_quarantine/    the only mutating crate: verified moves, restore, purge
  prohori_analyzer/      bounded top-N aggregation
  prohori_scanner/       read-only traversal engine
  prohori_database/      SQLite migrations and scan history
  prohori_bridge/        flutter_rust_bridge API + engine orchestration
docs/                    product, architecture, security, testing, platform, ADRs
scripts/check.sh         all local quality gates
```

## Build and run

Prerequisites (verified versions): Flutter 3.50.1 stable (Dart 3.14.0), Rust 1.97.0
(pinned in `rust-toolchain.toml`). Linux also needs `libgtk-3-dev`, `ninja-build`,
`clang`, `cmake` and `pkg-config`.

```bash
cd apps/desktop
flutter pub get
flutter run -d linux        # or: -d macos / -d windows (not yet verified)
flutter build linux --release
```

The Rust crate is compiled automatically by cargokit during the Flutter build.

### Linux packages

```bash
scripts/package_linux.sh            # dist/prohori-<ver>-linux-x64.tar.gz, .deb, SHA256SUMS
PROHORI_SIGNING_KEY=<gpg-key-id> PROHORI_MAINTAINER="Name <email>" scripts/package_linux.sh
```

Without a signing key the artifacts are unsigned and the script says so. Installing and using
the app is described in the [user guide](docs/user/USER_GUIDE.md).

If you change anything in `crates/prohori_bridge/src/api`, regenerate the bridge:

```bash
cargo install flutter_rust_bridge_codegen --version 2.13.0 --locked
cd apps/desktop && flutter_rust_bridge_codegen generate
```

## Test

```bash
scripts/check.sh                 # fmt, clippy, Rust tests, codegen drift, Dart analyze/tests
scripts/check.sh --integration   # + end-to-end tests with the real engine (xvfb on Linux);
                                 #   detection runs against a temporary fake HOME
scripts/check.sh --deps          # + OSV.dev vulnerability scan of Cargo.lock and pubspec.lock
cargo run --release -p prohori_scanner --example bench_scan   # scanner benchmark
scripts/bench_app.sh             # app launch, memory, idle CPU, network (Linux, Xvfb)
```

Tests only ever use synthetic fixtures in temporary directories.

## Data and privacy

Scan history (paths, sizes, counts; never file contents) is stored in
`prohori.sqlite3` in the per-user application support directory
(Linux: `~/.local/share/dev.prohori.prohori/`). Settings › Diagnostics shows the exact
path. Prohori makes no network requests.

## License

Not yet chosen. A `LICENSE` file will be added once the project owner decides. Until then the
packages must not be published (release blocker B-1).

## Documentation

- [Product requirements](docs/product/PRODUCT_REQUIREMENTS.md)
- [System architecture](docs/architecture/SYSTEM_ARCHITECTURE.md) · [Module boundaries](docs/architecture/MODULE_BOUNDARIES.md)
- [Threat model](docs/security/THREAT_MODEL.md) · [Cleanup safety policy](docs/security/CLEANUP_SAFETY.md)
- [Test strategy](docs/testing/TEST_STRATEGY.md) · [Platform support](docs/platform/PLATFORM_SUPPORT.md)
- [Architecture decision records](docs/decisions/)
- [User guide](docs/user/USER_GUIDE.md) · [Release checklist](docs/release/RELEASE_CHECKLIST.md) · [Changelog](CHANGELOG.md) · [Security policy](SECURITY.md)
- [Security review](docs/security/SECURITY_REVIEW.md) · [Performance](docs/testing/PERFORMANCE.md) · [Accessibility](docs/testing/ACCESSIBILITY.md)
