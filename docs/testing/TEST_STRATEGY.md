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
| Platform | `crates/prohori_platform` | Linux/XDG, macOS, Windows resolution; relative/empty vars ignored; missing home is unknown |
| Detectors | `crates/prohori_discovery/tests/detectors.rs` | Claude Code/Codex/Cursor fake-home layouts; `CLAUDE_CONFIG_DIR`/`CODEX_HOME`; links never followed; type mismatches → Unknown; per-OS paths; deterministic, no side effects; source guard |
| Classifier | `crates/prohori_classifier` | Protected-name override from every class; evidence bar; secrets/links/oversize inside disposable dirs; **exhaustive monotonicity** |
| Discovery engine | `crates/prohori_bridge/src/discovery_engine.rs` | Classify → measure → persist exact totals; classifier overrides a planted secret; cancelled run not current; interrupted run reconciled |
| Quarantine | `crates/prohori_quarantine/src/tests.rs` | Round trip; modified, replaced, symlink-swapped and parent-replaced targets refused; symlinked parent refused; restore conflict and missing parent; purge confined and link-safe; 0700 store |
| Cleanup planner | `crates/prohori_cleanup/src/tests.rs` | Only VD and low-risk review offered; running/unknown process, other volume, links inside block; approval rules; revalidation catches nested change, tool start, new secret, replacement, deletion; source guard |
| Cleanup engine | `crates/prohori_bridge/src/cleanup_engine/tests.rs` | Approve → quarantine → restore → purge; alongside restore; one-shot approvals; running tool; change after approval; cancel; every reconciliation state |
| Dart unit | `apps/desktop/test/format_test.dart`, `scan_controller_test.dart` | Formatting; controller lifecycle, early cancel, stream errors, stream closing without result, settings locked while busy |
| Widget | `apps/desktop/test/app_test.dart` | Navigation, honest unavailable states, full scan flow with fake engine, cancelled/failed states, history → report, issues tab, a11y guidelines (tap-target labels, text contrast) |
| Integration | `apps/desktop/integration_test/scan_flow_test.dart` | Real UI + bridge + scanner + SQLite against a fixture; exact sizes; history persisted; fixture unchanged |
| Integration | `apps/desktop/integration_test/cleanup_flow_test.dart` | Real app with fake HOME: review → acknowledge → confirm → quarantine → restore via the UI. In a PID namespace (check.sh, Linux) it exercises the full path; with a visible Claude Code process, it verifies the blocked path |
| Integration | `apps/desktop/integration_test/discovery_flow_test.dart` | Real app with `HOME` = fake home: three tools detected; exact per-classification totals; eligibility; tool data unchanged. Refuses to run on a real home |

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
