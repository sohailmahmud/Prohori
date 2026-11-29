# Prohori: notes for coding agents

Product brief: `docs/product/MASTER_PROMPT.md`. Current phase and status: `README.md#status`.

## Hard rules
- Safety over reclaimed bytes. Follow `docs/security/CLEANUP_SAFETY.md`. No autonomous or
  background deletion. Unknown/protected data is never cleanup-eligible.
- Only Rust mutates the filesystem, and only from Phase 3 onward, with revalidation. Flutter never does.
- `prohori_scanner` must stay read-only. Its `read_only_guard` test enforces this.
- No network, telemetry or accounts. Never fabricate numbers in the UI.
- Never run tests against real user data. Use temp dirs and synthetic fixtures. Detection tests use
  fake homes; the e2e detection test refuses to run unless `HOME` is a `prohori-fake-home.*` temp dir.
- Detector paths/classifications need a cited source (`docs/product/DETECTORS.md`, ADR-0006).
  Community evidence may protect, never mark disposable. Detectors never read file contents.
- Do not claim a platform works without building and testing on it.

## Commands
- All gates: `scripts/check.sh` (add `--integration` for the end-to-end test; Linux needs xvfb).
- Bridge API changed (`crates/prohori_bridge/src/api`): `cd apps/desktop && flutter_rust_bridge_codegen generate` (codegen 2.13.0).
- Flutter is 3.50.1. Material is imported from `package:material_ui/material_ui.dart`.
- Permission tests skip as root. Run test binaries as `nobody` (`setpriv --reuid=65534 --regid=65534 --clear-groups`) to cover them.

## Conventions
- New schema change: new numbered migration file. Never edit a released one.
- Decisions go in `docs/decisions/` as ADRs. Docs mark planned / implemented / verified distinctly.
