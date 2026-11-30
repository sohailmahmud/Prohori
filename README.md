# Prohori

**The storage management platform for AI-powered developers.**
*Take control of your developer storage. Clean intelligently. Protect what matters.*

Prohori (প্রহরী, "guard") is an offline-first desktop app that shows developers what is
using their disk: AI coding agents, build systems, dependency caches, containers and local
models. Over time it will help them reclaim space safely, with no guessing about what is
safe to remove.

> **Current status: Phase 5 (history, rules, automation; Linux).** Adds Insights (storage
> trends), your own protect and review-only rules, read-only scheduled scans and clipboard
> reports. Earlier phases: Prohori scans folders, detects AI
> coding tools (Claude Code, Cursor, Codex) and developer tooling (npm, pnpm, Yarn, Dart/Flutter,
> Gradle, Android SDK & Studio, Ollama, LM Studio), shows Docker's own disk-usage report, and
> classifies what they store with cited evidence. It can now move
> *verified-disposable* and *low-risk, explicitly reviewed* items into a quarantine after you
> approve a preview. Every item is re-checked immediately before it moves, and everything can
> be restored. It never deletes unless you delete from quarantine and type `DELETE`.

## Principles

Safety before storage recovery · transparency before automation · local-first, no account,
no telemetry, no network · explicit approval before any destructive operation (future
phases) · unknown data is never cleanup-eligible. The full brief is in
[`docs/product/MASTER_PROMPT.md`](docs/product/MASTER_PROMPT.md).

## Status

| Area | State |
|---|---|
| Flutter desktop shell, 8-section navigation, dark/light themes | Implemented, tested (Linux) |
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
| Ecosystem detectors, insights, scheduling | Planned, Phases 4–5 |

## Repository layout

```text
apps/desktop/            Flutter desktop app (UI only; no filesystem mutation)
  lib/app/               app, theme, navigation shell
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
```

Tests only ever use synthetic fixtures in temporary directories.

## Data and privacy

Scan history (paths, sizes, counts; never file contents) is stored in
`prohori.sqlite3` in the per-user application support directory
(Linux: `~/.local/share/dev.prohori.prohori/`). Settings › Diagnostics shows the exact
path. Prohori makes no network requests.

## License

Not yet chosen. A `LICENSE` file will be added once the project owner decides.

## Documentation

- [Product requirements](docs/product/PRODUCT_REQUIREMENTS.md)
- [System architecture](docs/architecture/SYSTEM_ARCHITECTURE.md) · [Module boundaries](docs/architecture/MODULE_BOUNDARIES.md)
- [Threat model](docs/security/THREAT_MODEL.md) · [Cleanup safety policy](docs/security/CLEANUP_SAFETY.md)
- [Test strategy](docs/testing/TEST_STRATEGY.md) · [Platform support](docs/platform/PLATFORM_SUPPORT.md)
- [Architecture decision records](docs/decisions/)
