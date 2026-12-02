# Platform Support

| Platform | Build | Tests | Status |
|---|---|---|---|
| Linux x64 (Ubuntu 24.04) | `flutter build linux --release` ✅ | Rust ✅, Flutter ✅, integration ✅ (xvfb) | **Verified** |
| macOS (`macos-latest`, arm64) | `flutter build macos --release` ✅ in CI | Rust ✅, Flutter widget ✅ in CI; end-to-end not run | **Builds and tests pass; app not yet launched** |
| Windows (`windows-2022`) | `flutter build windows --release` ✅ in CI | Rust ✅, Flutter widget ✅ in CI; end-to-end not run | **Builds and tests pass; app not yet launched** |

CI (2026-12-02) builds the app and runs every Rust and Flutter test on all three platforms.
That is not yet full support: nobody has launched the app on macOS or Windows, the
end-to-end tests run on Linux only, and cleanup stays disabled on Windows (the quarantine
store is unsupported there) and on macOS until a process check exists. On Windows, tests
that need the quarantine store run on Unix only; a Windows test checks that cleanup is
refused there.

## Packaging

| Platform | Artifact | Signing | Status |
|---|---|---|---|
| Linux x64 | `.deb` (installs to `/opt/prohori`, `/usr/bin/prohori`, desktop entry, icons) and tarball, via `scripts/package_linux.sh` | GPG detached signatures + `SHA256SUMS` | **Verified**: installed, launched, purged on Ubuntu 24.04; signing verified with a throwaway key |
| macOS | Zipped `Prohori.app` (`.github/workflows/release.yml`) | `codesign` + notarization when secrets are set | **Never run** |
| Windows x64 | Zipped release folder (`.github/workflows/release.yml`) | `signtool` when secrets are set | **Never run**; no installer yet |

## Behaviour by platform

| Capability | Linux / macOS | Windows |
|---|---|---|
| No-follow metadata | `lstat` via `DirEntry::metadata` | Find data via `DirEntry::metadata` (no follow) |
| Symlinks | Counted, never entered | Counted, never entered |
| Reparse points (junctions, mount points) | n/a | Detected by `FILE_ATTRIBUTE_REPARSE_POINT`, not entered (**unverified**) |
| Mount boundary | `st_dev` comparison | **Not implemented.** Needs a volume-serial adapter |
| Allocated size | `st_blocks × 512` | **Not reported** (`GetCompressedFileSizeW` planned) |
| Hard-link dedupe | `(st_dev, st_ino)` when `nlink > 1` | **Not implemented** (file index via handle planned) |
| Data directory | XDG data home (`~/.local/share/dev.prohori.prohori`), `~/Library/Application Support/…` on macOS | `%APPDATA%\…` via `path_provider` |

## macOS notes

TCC protects folders such as Desktop, Documents and Downloads. Scanning them may produce
permission-denied issues until the user grants access. Prohori reports these rather than
implying access. App Sandbox entitlements for user-selected folders must be reviewed before
distribution. The only entitlement added is `com.apple.security.files.user-selected.read-only`, which the folder picker needs. Read-only matches this milestone. Not yet verified on a Mac.

## Linux notes

Requires GTK 3. Respect XDG conventions. System-owned paths are scanned only if the user
selects them and has read access.

## Detector locations

Per-OS locations for each tool are in [`../product/DETECTORS.md`](../product/DETECTORS.md). The
path *resolution* for macOS and Windows is unit-tested on Linux. Detection on a real macOS or
Windows machine is **unverified**.

## Cleanup and quarantine

| Platform | Status |
|---|---|
| Linux | Implemented and verified (unit, engine and end-to-end tests) |
| macOS | Same Unix code path (`renameatx_np` for no-replace). The quarantine crate compiles for `x86_64-apple-darwin`; **never run**. The running-tool check is not implemented, so cleanup is blocked there today |
| Windows | **Blocked**: no identity-verified file operations yet. The quarantine crate compiles for `x86_64-pc-windows-msvc` with stubs that return "unsupported" |

## Phase 4 notes

- Windows defaults come from the vendors' docs (`%LocalAppData%\npm-cache`,
  `%LOCALAPPDATA%\Pub\Cache`, `%LOCALAPPDATA%\Android\Sdk`, `%APPDATA%`/`%LOCALAPPDATA%\Google\AndroidStudio*`).
  They are resolved in unit tests only; **never run on Windows**.
- The Docker adapter looks for `docker.exe` on Windows; it has not been run there or on macOS.
- Process names used for blocking cleanup (`npm`, `dart`, `java`, `studio`, …) are matched via
  `/proc` on Linux only.
