# Prohori: notes for coding agents

Product brief: `docs/product/MASTER_PROMPT.md`. Current phase and status: `README.md#status`.

## Hard rules
- Safety over reclaimed bytes. Follow `docs/security/CLEANUP_SAFETY.md`. No autonomous or
  background deletion. Unknown/protected data is never cleanup-eligible.
- Only `prohori_quarantine` mutates the filesystem (ADR-0009); everything else stays read-only
  with source guards. Never add a delete/move path elsewhere. Cleanup = quarantine, never direct deletion.
- Cleanup must go through preview → one-shot approval → revalidation (ADR-0010) and the journal
  (ADR-0011). Never offer Protected/Unknown/high-risk items; never run cleanup in the background.
- `prohori_scanner` must stay read-only. Its `read_only_guard` test enforces this.
- No network, telemetry or accounts. Never fabricate numbers in the UI.
- Never run tests against real user data. Use temp dirs and synthetic fixtures. Detection tests use
  fake homes; the e2e detection test refuses to run unless `HOME` is a `prohori-fake-home.*` temp dir.
- Detector paths/classifications need a cited source (`docs/product/DETECTORS.md`, ADR-0006).
  Community evidence may protect, never mark disposable. Detectors never read file contents.
- Detector roots go through `RootSpec { home, .. }`; never inspect a root at or above home (ADR-0012).
  `NameMatch::Any` may only protect. External CLIs only via `prohori_adapters` (ADR-0013): fixed
  read-only args, no shell, env allowlist, timeout; never mutate Docker or touch its internal folders.
- User rules are protect or review-only (ADR-0014); never add a "disposable" rule kind. Use
  `discover_classified` for any classification; rules are re-read before every move.
- The scheduler is read-only (ADR-0015, source guard). Reports go to the clipboard; don't add file writes.
- Do not claim a platform works without building and testing on it.

## Commands
- All gates: `scripts/check.sh` (add `--integration` for the end-to-end test; Linux needs xvfb; `--deps` for the OSV scan).
- Benchmarks: `cargo run --release -p prohori_scanner --example bench_scan`; `scripts/bench_app.sh`. Packages: `scripts/package_linux.sh`.
- Release status and blockers: `docs/release/RELEASE_CHECKLIST.md`. Prohori is open source under Apache-2.0 (public repo).
- Dependency changed (`Cargo.lock`): `python3 scripts/third_party_licenses.py` regenerates the bundled Rust notices (a gate checks it).
  New dependencies must have an Apache-2.0-compatible permissive license; no copyleft.
- Windows installer: `packaging/windows/prohori.iss` (Inno Setup, built in CI). Windows signing goes through SignPath
  (`docs/release/CODE_SIGNING.md`, configs in `packaging/signpath/`); only sign our own binaries, keep metadata restrictions.
- Bridge API changed (`crates/prohori_bridge/src/api`): `cd apps/desktop && flutter_rust_bridge_codegen generate` (codegen 2.13.0).
- Flutter is 3.50.1. Material is imported from `package:material_ui/material_ui.dart`.
- UI follows Apple HIG (ADR-0016): style through `lib/app/theme.dart` tokens and shared widgets, use `CupertinoIcons`,
  `ToolbarPage(header: PageHeader(...))` for every page, `showSheet()` for dialogs, `separated()` for grouped rows. Check new colour pairings against WCAG AA.
- Permission tests skip as root. Run test binaries as `nobody` (`setpriv --reuid=65534 --regid=65534 --clear-groups`) to cover them.

## Conventions
- New schema change: new numbered migration file. Never edit a released one.
- Decisions go in `docs/decisions/` as ADRs. Docs mark planned / implemented / verified distinctly.
