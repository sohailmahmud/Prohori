# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org).

## [0.1.1] - Unreleased

### Added
- Windows installer (`prohori-<version>-windows-x64-setup.exe`, Inno Setup): per-user install
  without an administrator prompt, Start menu entry, optional desktop icon, uninstaller.
  Uninstalling never removes Prohori's data or quarantine.
- Windows code signing through SignPath (free for open source), set up in the release
  workflow; it switches on once the SignPath Foundation approves the project. Code signing
  policy: `docs/release/CODE_SIGNING.md`.

### Changed
- Windows file properties now show product "Prohori" and publisher "The Prohori Authors".

## [0.1.0] - 2026-12-03

First public release. **Linux is verified.** macOS and Windows are previews: they build and
pass every automated test in CI but have not been launched by hand, and cleanup is disabled
on both. Packages are not code-signed yet. See `docs/release/notes/v0.1.0.md`.

### Added
- Read-only folder scanner: streaming progress, cancellation, symlink, mount and hard-link
  handling, largest files and folders, issue list, SQLite scan history.
- Detectors for Claude Code, Cursor and Codex, and for npm, pnpm, Yarn, Dart/Flutter pub cache,
  Gradle, Android SDK and Studio, Ollama and LM Studio. Every classification cites its source.
- Docker disk usage through `docker system df` (read-only, on request).
- Cleanup Center: preview, one-time approval valid for 15 minutes, re-check immediately before
  each move, quarantine, restore, and permanent delete only after typing `DELETE`.
- Cleanup journal with recovery after a crash or restart.
- Insights: storage trends, change per tool and per folder; clipboard reports with optional
  redaction.
- Your own rules: protect a folder, or mark it for review. Rules can never make anything
  disposable.
- Scheduled read-only scans while the app is open.
- macOS-style interface: sidebar, fixed toolbars, sheets, tables, menu bar (macOS) and
  keyboard shortcuts (⌘1–⌘7, ⌘,; Ctrl elsewhere). Follows the system's light or dark
  appearance. Inter font on Linux and Windows (SIL OFL 1.1).
- Keyboard navigation; labelled controls; WCAG AA text contrast in both appearances.
- Linux tarball and `.deb` packaging with checksums and optional GPG signatures.

### Design
- macOS-style interface (ADR-0016) and a new vault-door app icon on every platform.

### Platforms and CI
- CI builds the app and runs every Rust and Flutter test on Linux, macOS and Windows.
- The release workflow publishes Linux (`.deb`, tarball), macOS and Windows packages with one
  `SHA256SUMS` when a `v*` tag is pushed.

### Licensing
- Open source under the Apache License 2.0 (`LICENSE`, `NOTICE`).
- Third-party notices for every bundled Rust crate, Dart package and the Inter font, shown in
  Settings › Open-source licenses and shipped in the packages.

### Security
- The cleanup lock is released on every path (it could previously stay held until restart).
- The application data directory is created owner-only (0700).
- Dependency vulnerability scan in CI (OSV.dev).
