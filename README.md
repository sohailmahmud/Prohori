<div align="center">

<img src="packaging/icons/prohori-128.png" alt="Prohori app icon" width="96" height="96">

# Prohori

**Safe, explainable storage cleanup for developer machines.**

Prohori shows what AI coding agents, build tools, dependency caches, containers and local
models are storing on your disk, explains every location with a cited source, and reclaims
space only through a reversible, approval-gated quarantine.

`Offline` · `No account` · `No telemetry` · `Read-only by default` · `Reversible cleanup`

**[Download Prohori 0.1.0](https://github.com/sohailmahmud/Prohori/releases/latest)** · Linux · macOS (preview) · Windows (preview) · Apache-2.0

</div>

> [!IMPORTANT]
> **Version 0.1.0 is the first public release.** Linux is verified. macOS and Windows are
> **previews**: they build and pass every automated test, but have not yet been launched by
> hand, and cleanup is turned off on both. Packages are not code-signed yet. See
> [Project status](#project-status) for exactly what is verified and what is open.

---

## Contents

- [Why Prohori](#why-prohori)
- [Screenshots](#screenshots)
- [Capabilities](#capabilities)
- [How cleanup stays safe](#how-cleanup-stays-safe)
- [Supported tools](#supported-tools)
- [Platform support](#platform-support)
- [Security and privacy](#security-and-privacy)
- [Performance](#performance)
- [Accessibility and design](#accessibility-and-design)
- [Installation](#installation)
- [Using Prohori](#using-prohori)
- [Architecture](#architecture)
- [Development](#development)
- [Project status](#project-status)
- [Documentation](#documentation)
- [Code signing policy](#code-signing-policy)
- [Contributing, security and license](#contributing-security-and-license)

---

## Why Prohori

AI-assisted development leaves a lot behind: agent sessions and transcripts, debug logs,
package caches, Gradle and SDK downloads, container layers and multi-gigabyte local models.
Generic disk cleaners cannot tell a regenerable cache from a conversation history or a
credential file, so they either miss the space or delete the wrong thing.

Prohori takes the opposite approach to a cleaner:

| Principle | What it means in the product |
|---|---|
| **Safety before reclaimed bytes** | Only data the tool's own documentation describes as regenerated is ever offered. Protected and unknown data is never offered. |
| **Transparency before automation** | Every location shows what it is, why it is classified that way, and the source that says so. |
| **Reversible by default** | Cleanup moves items into a quarantine. Nothing is deleted unless you delete it from quarantine and type `DELETE`. |
| **Local-first** | No account, no telemetry, no network requests. Measured with `strace`: no internet sockets are opened. |
| **Honest numbers** | The UI shows measured values only. If something was not measured, it says so. |

## Screenshots

Sample data from a synthetic home folder, Linux build.

| Overview | Applications |
|---|---|
| ![Overview: storage totals by classification and recent scans](docs/assets/screenshots/overview-light.png) | ![Applications: detected tools with per-location classification and sources](docs/assets/screenshots/applications-dark.png) |
| **Explorer** | **Cleanup confirmation** |
| ![Explorer: read-only folder scan with a size table](docs/assets/screenshots/explorer-light.png) | ![Cleanup: confirmation sheet listing what will move to quarantine](docs/assets/screenshots/cleanup-sheet-dark.png) |

## Capabilities

| Area | What you get |
|---|---|
| **Detection** | Finds supported AI tools and developer caches in their documented locations and classifies each folder as Protected, Unknown, Needs review or Verified disposable, with a cited source. Detection reads directory listings and sizes, never file contents. |
| **Explorer** | A read-only scan of any folder: logical and allocated size, file and folder counts, largest folders and files, and anything that could not be measured. Symlinks are counted but never followed; other filesystems are skipped by default. |
| **Cleanup Center** | A preview of what can move, why, and what happens if it does. Low-risk review items need an explicit acknowledgement per item. |
| **Quarantine** | Restore any item, with a choice when something now exists at the original location (nothing is ever overwritten), or delete permanently after typing `DELETE`. |
| **Insights** | Storage over time from completed detections and scans, change per tool and per folder, and reports copied to the clipboard, optionally with every path removed. |
| **Automation** | Read-only scheduled scans while the app is open, and your own rules: protect a folder, or mark one for review. A rule can never make anything disposable. |
| **Docker** | Docker's own `docker system df` report, on request. Prohori never changes Docker storage or touches Docker's internal folders. |

## How cleanup stays safe

Cleanup is the only operation that changes files, and it runs only when you start it.

```text
 Detect & classify ──► Preview ──► One-time approval ──► Re-check each item ──► Move to quarantine
  (read-only)          (you read)   (valid 15 minutes,    (changed? tool         (journaled; restore
                                     used once)            running? skipped)      any time)
```

- **Only documented caches are offered.** An item is offered only if it is *Verified
  disposable* or a *low-risk* review item you acknowledged. Protected, Unknown and higher-risk
  items are never offered. Community reports can protect data, but never mark it disposable.
- **Monotonic safety guards.** The classifier can only make an item safer. Credentials, keys,
  databases and version-control folders are always protected, and a disposable folder that
  contains secrets, links or unexpectedly large data is no longer offered.
- **Re-checked at the last moment.** Immediately before each move, Prohori re-verifies the item's
  identity, size, contents, classification and your rules, and checks whether the owning tool
  is running. Anything that changed is skipped and the reason is shown.
- **One mutating component.** Only the `prohori_quarantine` crate can change the filesystem. It
  uses handle-relative, no-replace moves so a swapped path cannot redirect a move. Every other
  crate is read-only, and source-guard tests fail the build if that changes.
- **Crash-safe.** Every move is journaled. After a crash or restart Prohori finishes or rolls back
  interrupted moves and flags anything it cannot resolve.
- **No background deletion.** Nothing is ever cleaned automatically or on a schedule.

Full policy: [Cleanup safety](docs/security/CLEANUP_SAFETY.md) ·
[ADR-0010](docs/decisions/0010-what-cleanup-may-offer.md) ·
[ADR-0011](docs/decisions/0011-cleanup-journal-and-recovery.md).

## Supported tools

Every location and classification is backed by a cited source in the
[detector evidence record](docs/product/DETECTORS.md).

| Tool | What Prohori can offer for cleanup | Always protected (examples) |
|---|---|---|
| **Claude Code** | `cache/` (verified disposable); debug logs, shell snapshots and similar (review) | credentials, `settings.json`, `.claude.json`, projects and transcripts, history, skills |
| **OpenAI Codex CLI** | `packages/` (review) | `auth.json`, `config.toml`, sessions, history |
| **Cursor** | Nothing yet: cache folders are Unknown until documented | `User/` settings and chat-history databases, MCP config |
| **npm** | `_cacache` (verified disposable) | — |
| **pnpm** | Nothing: the store is medium risk (hard links); use `pnpm store prune` | — |
| **Yarn (Berry)** | Nothing: the global folder's layout is undocumented, so it is Unknown | — |
| **Dart & Flutter pub cache** | `hosted/`, `git/` (low-risk review) | global executables and activated tools |
| **Gradle** | `caches/`, `wrapper/` (low-risk review) | `init.d/`, `gradle.properties` |
| **Android SDK & Studio** | Nothing: SDK, emulators and settings are protected | every SDK component, AVDs, adb keys |
| **Ollama, LM Studio** | Nothing: local models are inventory only | models |
| **Docker** | Nothing: inventory via `docker system df` only | all Docker storage |

## Platform support

| Platform | Build | Tests | Packages | Status |
|---|---|---|---|---|
| **Linux x64** (Ubuntu 24.04) | ✅ | ✅ unit, widget, end-to-end | `.deb` and tarball, verified install and launch | **Verified** |
| **macOS** | ✅ in CI | ✅ unit and widget in CI | Zipped `.app` (ad-hoc signed; Developer ID and notarization hooks ready) | **Preview**: not yet launched by hand. Cleanup off until a process check exists |
| **Windows 10/11** | ✅ in CI | ✅ unit and widget in CI | Installer (Inno Setup) and zip; SignPath signing set up, pending approval | **Preview**: not yet launched by hand. Cleanup off |

Prohori does not claim a platform works until it has been built and tested there.
Details: [Platform support](docs/platform/PLATFORM_SUPPORT.md).

## Security and privacy

| Control | Implementation |
|---|---|
| **No network** | No telemetry, analytics, update checks or accounts. Verified with `strace`: no `AF_INET`/`AF_INET6` sockets. |
| **Local data only** | History stores paths, sizes and counts, never file contents, in an owner-only (`0700`) folder: `~/.local/share/dev.prohori.prohori/` on Linux. |
| **Least privilege** | Runs as your user; no elevated helper, no background service, no launch agent. |
| **External tools** | Only through fixed, read-only arguments: no shell, an allow-listed environment and a timeout ([ADR-0013](docs/decisions/0013-read-only-cli-adapters.md)). |
| **Supply chain** | Every locked Rust crate and Dart package is checked against OSV.dev in CI; 237 packages, no known vulnerabilities at the last scan. |
| **Review** | Phase 6 security review fixed two issues; open items are tracked ([Security review](docs/security/SECURITY_REVIEW.md), [Threat model](docs/security/THREAT_MODEL.md)). |
| **Release integrity** | One `SHA256SUMS` per release; Windows signing through SignPath ([policy](#code-signing-policy)); GPG signatures for Linux and Developer ID notarization for macOS when their keys are configured. |

## Performance

Measured on a 4-vCPU Linux container without a GPU, release builds, synthetic data.
These are measurements, not guarantees. Method and caveats: [Performance](docs/testing/PERFORMANCE.md).

| Measure | Result | Target |
|---|---:|---:|
| Scan 1,000,000 files (warm cache) | 0.70 s, ~1.43M files/s | — |
| Scan 1,000,000 files (cold cache) | 3.01 s, ~332k files/s | — |
| Scanner peak memory | 3 MiB, independent of tree size | — |
| Cancel acknowledged | 53 ms | — |
| App first frame | 1.62–1.68 s | < 3 s ✅ |
| Idle CPU | 0.00% | minimal ✅ |
| Idle memory | 354 MB under software rendering | < 250 MB ⚠️ to be measured on GPU hardware |

## Accessibility and design

- Follows Apple's Human Interface Guidelines for macOS on every platform: a sidebar, fixed
  toolbars, sheets, tables and SF Symbols-style icons ([ADR-0016](docs/decisions/0016-apple-hig-design-language.md)).
- Follows the system's light or dark appearance. Every text pairing meets WCAG AA contrast
  (4.5:1), checked on every page in both appearances by automated tests.
- Fully keyboard operable, with labelled controls for screen readers.
- A manual screen-reader pass has not been done yet. Details: [Accessibility](docs/testing/ACCESSIBILITY.md).

## Installation

Download the files for your platform from the **[latest release](https://github.com/sohailmahmud/Prohori/releases/latest)**, then check them
against `SHA256SUMS`:

```bash
sha256sum -c SHA256SUMS --ignore-missing          # Linux
shasum -a 256 -c SHA256SUMS --ignore-missing      # macOS
```

On Windows: `Get-FileHash .\prohori-0.1.0-windows-x64-unsigned.zip -Algorithm SHA256`, and
compare with the matching line in `SHA256SUMS`.

### Linux (verified)

| Package | Install |
|---|---|
| Debian / Ubuntu: `prohori_0.1.0_amd64.deb` | `sudo apt install ./prohori_0.1.0_amd64.deb`, then start **Prohori** from the app menu or run `prohori` |
| Any distribution: `prohori-0.1.0-linux-x64.tar.gz` (needs GTK 3) | Extract it and run `prohori-0.1.0-linux-x64/prohori` |

To uninstall: `sudo apt remove prohori`. Your history and quarantine stay in
`~/.local/share/dev.prohori.prohori/`. **Restore or permanently delete quarantined items
before removing that folder.**

### macOS (preview)

1. Unzip `prohori-0.1.0-macos-unsigned.zip` and move **Prohori** to Applications.
2. The app is not notarized yet, so the first time, right-click it and choose **Open** (or
   allow it in System Settings › Privacy & Security).

Detection, Explorer, Insights and rules work; cleanup is turned off until Prohori can check
for running tools on macOS.

### Windows 10/11 (preview)

- **Installer** (from the next release): run `prohori-<version>-windows-x64-setup.exe`. It installs
  for your user without an administrator prompt, adds a Start menu entry, and can be removed
  from **Settings › Apps**. Uninstalling never removes your Prohori data or quarantine.
- **Portable** (0.1.0): unzip `prohori-0.1.0-windows-x64-unsigned.zip` and run `prohori.exe`.

Until code signing is active, Windows files are unsigned and SmartScreen may warn: choose
**More info** › **Run anyway**. Signing is set up through SignPath and switches on once
approved; see the [code signing policy](#code-signing-policy).

Detection, Explorer, Insights and rules work; cleanup is turned off on Windows.

### Build from source

See [Development](#development).

## Using Prohori

1. **Applications → Detect applications** finds supported tools and explains what each folder
   holds. This step is read-only.
2. **Cleanup → Review cleanup** shows what could move to quarantine. Close the tools whose data
   you want to clean first: Prohori will not move data for a running tool.
3. Select items, acknowledge any that need review, and confirm. Each item is re-checked just
   before it moves.
4. **Quarantine** restores items, or deletes them permanently after you type `DELETE`.

| Shortcut (Linux, Windows) | macOS | Action |
|---|---|---|
| Ctrl+1 … Ctrl+7 | ⌘1 … ⌘7 | Overview, Applications, Explorer, Cleanup, Quarantine, Insights, Automation |
| Ctrl+, | ⌘, | Settings |

Full walkthrough: [User guide](docs/user/USER_GUIDE.md).

## Architecture

A Flutter desktop UI over a Rust engine, connected by a typed
[flutter_rust_bridge](https://github.com/fzyzcjy/flutter_rust_bridge) API, with SQLite for history.

```text
apps/desktop (Flutter, UI only; never touches the filesystem)
        │ typed async calls and streams (flutter_rust_bridge 2.13.0)
crates/prohori_bridge ── engine orchestration, scheduler, reports
   ├── prohori_scanner      read-only traversal          ├── prohori_discovery   detectors, rule engine
   ├── prohori_analyzer     bounded top-N aggregation    ├── prohori_classifier  monotonic safety guards
   ├── prohori_cleanup      preview, approval, re-check  ├── prohori_adapters    read-only CLI adapters
   ├── prohori_database     SQLite migrations, history   ├── prohori_platform    per-OS known folders
   ├── prohori_filesystem   no-follow metadata           └── prohori_core        shared contracts
   └── prohori_quarantine   the ONLY crate that changes files: moves, restore, purge
```

Design decisions are recorded as [architecture decision records](docs/decisions/).
Further reading: [System architecture](docs/architecture/SYSTEM_ARCHITECTURE.md) ·
[Module boundaries](docs/architecture/MODULE_BOUNDARIES.md) ·
[Detector SDK (design)](docs/architecture/DETECTOR_SDK.md).

## Development

### Prerequisites

| Tool | Version |
|---|---|
| Flutter | 3.50.1 stable (Dart 3.14.0) |
| Rust | 1.97.0, pinned in `rust-toolchain.toml` |
| flutter_rust_bridge_codegen | 2.13.0 (only when the bridge API changes) |
| Linux build dependencies | `libgtk-3-dev`, `ninja-build`, `clang`, `cmake`, `pkg-config` |

### Build and run

```bash
cd apps/desktop
flutter pub get
flutter run -d linux                 # macOS and Windows build in CI but are not yet verified by hand
flutter build linux --release        # cargokit compiles the Rust engine automatically
```

After changing anything in `crates/prohori_bridge/src/api`, regenerate the bridge:

```bash
cargo install flutter_rust_bridge_codegen --version 2.13.0 --locked
cd apps/desktop && flutter_rust_bridge_codegen generate
```

### Quality gates

```bash
scripts/check.sh                 # format, clippy, Rust tests, codegen drift, Flutter analyze and tests
scripts/check.sh --integration   # + end-to-end tests with the real engine against a temporary fake HOME
scripts/check.sh --deps          # + OSV.dev vulnerability scan of every lockfile
```

| Suite | Count |
|---|---:|
| Rust unit, filesystem, guard and engine tests | 156 |
| Flutter widget, accessibility, shortcut and license tests | 66 |
| End-to-end tests (scan, detection, cleanup) | 3 |

Tests only ever use synthetic fixtures in temporary folders; the detection test refuses to run
against a real home folder. Permission tests are skipped as root; run them as an unprivileged
user (see [`CLAUDE.md`](CLAUDE.md)). Strategy: [Test strategy](docs/testing/TEST_STRATEGY.md).

### Packaging

```bash
scripts/package_linux.sh       # dist/: tarball, .deb, SHA256SUMS
PROHORI_SIGNING_KEY=<gpg-key-id> PROHORI_MAINTAINER="Name <email>" scripts/package_linux.sh
```

Benchmarks: `cargo run --release -p prohori_scanner --example bench_scan` and `scripts/bench_app.sh`.

### Repository layout

```text
apps/desktop/        Flutter app: lib/app (shell, theme, menus), lib/features (one folder per section)
crates/              Rust engine crates (see Architecture)
docs/                product, architecture, security, testing, platform, release, user docs and ADRs
packaging/           icons and the Linux desktop entry
scripts/             quality gates, dependency scan, benchmarks, packaging
.github/workflows/   CI and the manual release workflow
```

## Project status

| Area | Status |
|---|---|
| Phases 0–5: scanner, detectors, safe cleanup, ecosystem detectors, insights, rules, scheduling | **Done**, verified on Linux |
| Phase 6: security review, dependency scan, benchmarks, accessibility, Linux packages | **Done** on Linux |
| macOS-style interface (ADR-0016), vault-door app icon | **Done** on Linux; macOS menu bar, title bar and system font not yet run on a Mac |
| **Release 0.1.0** | **Published** for Linux (verified), macOS and Windows (previews), unsigned |
| Detector SDK for third-party detectors | Design only |

### Open before a fully supported release

| # | Item | Owner |
|---|---|---|
| B-2 | Real maintainer identity for packages | Project owner |
| B-3 | Release signing keys (GPG, Apple Developer ID, Authenticode) | Project owner |
| B-4 | Launch and verify macOS and Windows, and enable cleanup there | Engineering |
| B-5 | Measure memory on GPU hardware (target < 250 MB) | Engineering |
| B-6 | Independent review of `prohori_quarantine` | Reviewer other than the author |
| B-7 | Manual screen-reader pass | Engineering |

Tracked in the [release checklist](docs/release/RELEASE_CHECKLIST.md). Changes are listed in
the [changelog](CHANGELOG.md).

## Documentation

| Audience | Documents |
|---|---|
| **Users** | [User guide](docs/user/USER_GUIDE.md) · [Changelog](CHANGELOG.md) |
| **Product** | [Product requirements](docs/product/PRODUCT_REQUIREMENTS.md) · [Detector evidence](docs/product/DETECTORS.md) · [Product brief](docs/product/MASTER_PROMPT.md) |
| **Security** | [Security policy](SECURITY.md) · [Threat model](docs/security/THREAT_MODEL.md) · [Cleanup safety](docs/security/CLEANUP_SAFETY.md) · [Security review](docs/security/SECURITY_REVIEW.md) |
| **Engineering** | [System architecture](docs/architecture/SYSTEM_ARCHITECTURE.md) · [Module boundaries](docs/architecture/MODULE_BOUNDARIES.md) · [ADRs](docs/decisions/) · [Platform support](docs/platform/PLATFORM_SUPPORT.md) |
| **Quality** | [Test strategy](docs/testing/TEST_STRATEGY.md) · [Performance](docs/testing/PERFORMANCE.md) · [Accessibility](docs/testing/ACCESSIBILITY.md) |
| **Release** | [Release checklist](docs/release/RELEASE_CHECKLIST.md) |

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

Windows releases are signed through SignPath once the project's application is approved; until
then they are published unsigned and named `-unsigned`. Only binaries built from this
repository by GitHub Actions are signed, and every signing request is approved by hand.

- **Committers and reviewers:** [repository collaborators](https://github.com/sohailmahmud/Prohori/graphs/contributors)
- **Approvers:** [repository owner](https://github.com/sohailmahmud)
- **Privacy:** this program will not transfer any information to other networked systems
  unless specifically requested by the user or the person installing or operating it.

Full policy, process and setup: [docs/release/CODE_SIGNING.md](docs/release/CODE_SIGNING.md).

## Contributing, security and license

- **Security and data-safety issues:** report privately through GitHub's *Report a
  vulnerability* on the **Security** tab. Anything that could make Prohori move or delete data
  it should protect counts as a security issue. See [SECURITY.md](SECURITY.md).
- **Bugs and requests:** open an issue. Describe folder layouts instead of attaching real data.
- **Contributing:** see [CONTRIBUTING.md](CONTRIBUTING.md) and the
  [Code of Conduct](CODE_OF_CONDUCT.md). Contributions are accepted under Apache-2.0.
- **License:** Copyright 2026 The Prohori Authors. Licensed under the
  [Apache License, Version 2.0](LICENSE); see also [NOTICE](NOTICE).
- **Third-party:** every bundled Rust crate, Dart package and the Inter typeface (SIL Open Font
  License 1.1) keeps its own license. All are permissive and Apache-2.0 compatible. Their notices
  ship with the app (Settings › Open-source licenses) and in the packages; the Rust list is
  generated by `scripts/third_party_licenses.py`.

---

<sub>Prohori (প্রহরী) means "guard" in Bengali.</sub>
