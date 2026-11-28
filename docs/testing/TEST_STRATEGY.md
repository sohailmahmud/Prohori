# Test Strategy

**Rule: never run tests against a real home directory, active workspace or AI agent data.**
Every filesystem test builds a synthetic fixture inside a fresh temporary directory.

## Levels

| Level | Location | What it covers |
|---|---|---|
| Rust unit | `crates/*/src` | Option validation, enum round-trips, cancel token, metadata kinds, root validation (relative, missing, file, symlinked, unreadable), top-N ordering/ties/capacity, accumulator merge and issue caps, migrations (idempotent, FK enforced, newer schema refused), report round-trip, double-finish rollback, interrupted reconciliation |
| Rust filesystem | `crates/prohori_scanner/tests/scan.rs` | Exact totals and rankings; concurrency-independence; top-N limits; Unicode and 200-level deep paths; empty and 4 GiB sparse files; symlinks to outside/loops/broken; hard links; FIFOs; permission-denied dirs; read-only files; cancellation before, during and after completion; progress accuracy; **tree unchanged after scan**; concurrent create/delete churn |
| Rust read-only guard | `prohori_scanner::read_only_guard` | Fails if mutating fs APIs appear in scanner source |
| Engine orchestration | `crates/prohori_bridge/src/engine.rs` | Stream → persist → reload; invalid roots create no session; dropped receiver cancels; restart marks running scans interrupted |
| Dart unit | `apps/desktop/test/format_test.dart`, `scan_controller_test.dart` | Formatting; controller lifecycle, early cancel, stream errors, stream closing without result, settings locked while busy |
| Widget | `apps/desktop/test/app_test.dart` | Navigation, honest unavailable states, full scan flow with fake engine, cancelled/failed states, history → report, issues tab, a11y guidelines (tap-target labels, text contrast) |
| Integration | `apps/desktop/integration_test/scan_flow_test.dart` | Real UI + bridge + scanner + SQLite against a fixture; exact sizes; history persisted; fixture unchanged |

## Privilege note

Root ignores permission bits, so permission tests print `skipped` when run as root. They were
verified by running the compiled test binaries as `nobody` (`setpriv --reuid=65534`). CI
runners are non-root.

## Not yet covered

Windows junctions and reparse points, Windows long paths, macOS TCC-protected folders,
cross-volume behaviour (needs a second mount), very large trees (millions of files)
benchmark and memory profiling, disk-full (relevant from Phase 3).

## Running

`scripts/check.sh` runs all gates. `scripts/check.sh --integration` adds the end-to-end test.
