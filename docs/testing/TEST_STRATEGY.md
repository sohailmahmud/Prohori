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
| Ecosystem detectors | `crates/prohori_discovery/tests/ecosystem.rs`, `src/rules.rs` | npm/pnpm/Yarn/pub/Gradle/Android/Ollama/LM Studio classifications; overrides at or above home refused (every override); other Google apps ignored; global invariant that anything offerable rests on official docs and is never credentials/sessions/models/user content |
| User rules | `prohori_classifier` (overlay), `prohori_bridge::rules_engine` | Monotonic overlay; protect covers descendants and containers; review refused for home, outside home, links, credentials, overlaps; a late protect rule stops an approved move; review-rule quarantine round trip |
| Scheduler & reports | `prohori_bridge::scheduler`, `::report` | Due logic (first run, interval), read-only effect, source guard; date and size formatting; redaction leaks nothing |
| Docker adapter | `crates/prohori_adapters` | Lenient parsing; fixed args; env allowlist (no leak); daemon errors; hung CLI killed at timeout; missing or relative PATH ⇒ not installed |
| Classifier | `crates/prohori_classifier` | Protected-name override from every class; evidence bar; secrets/links/oversize inside disposable dirs; **exhaustive monotonicity** |
| Discovery engine | `crates/prohori_bridge/src/discovery_engine.rs` | Classify → measure → persist exact totals; classifier overrides a planted secret; cancelled run not current; interrupted run reconciled |
| Quarantine | `crates/prohori_quarantine/src/tests.rs` | Round trip; modified, replaced, symlink-swapped and parent-replaced targets refused; symlinked parent refused; restore conflict and missing parent; purge confined and link-safe; 0700 store |
| Cleanup planner | `crates/prohori_cleanup/src/tests.rs` | Only VD and low-risk review offered; running/unknown process, other volume, links inside block; approval rules; revalidation catches nested change, tool start, new secret, replacement, deletion; source guard |
| Cleanup engine | `crates/prohori_bridge/src/cleanup_engine/tests.rs` | Approve → quarantine → restore → purge; alongside restore; one-shot approvals; running tool; change after approval; cancel; every reconciliation state |
| Dart unit | `apps/desktop/test/format_test.dart`, `scan_controller_test.dart` | Formatting; controller lifecycle, early cancel, stream errors, stream closing without result, settings locked while busy |
| Widget | `apps/desktop/test/app_test.dart` | Navigation, honest unavailable states, full scan flow with fake engine, cancelled/failed states, history → report, issues tab, a11y guidelines (tap-target labels, text contrast) |
| Integration | `apps/desktop/integration_test/scan_flow_test.dart` | Real UI + bridge + scanner + SQLite against a fixture; exact sizes; history persisted; fixture unchanged |
| Integration | `apps/desktop/integration_test/cleanup_flow_test.dart` | Real app with fake HOME: review → acknowledge → confirm → quarantine → restore via the UI. In a PID namespace (check.sh, Linux) it exercises the full path; with a visible Claude Code process, it verifies the blocked path |
| Widget (Phase 5) | `apps/desktop/test/phase5_test.dart` | Insights empty state, chart segments, table, per-tool and folder change, Overview trend, clipboard report, schedule changes, rule dialogs and refusal |
| Shortcuts | `apps/desktop/test/shortcuts_test.dart` | Ctrl+number opens sections; Ctrl+, opens Settings |
| Accessibility | `apps/desktop/test/accessibility_test.dart` | Every page populated, dark and light: labelled tap targets and text contrast; keyboard-only path to Review cleanup |
| Benchmarks (manual) | `prohori_scanner/examples/bench_scan.rs`, `scripts/bench_app.sh` | Scan throughput, memory and cancel latency; app first frame, memory, idle CPU, and no AF_INET/AF_INET6 sockets (strace) |
| Dependencies | `scripts/osv_scan.py` (CI `dependency-scan`) | Known vulnerabilities in locked crates and pub packages |
| Integration | `apps/desktop/integration_test/discovery_flow_test.dart` | Real app with `HOME` = fake home: three tools detected; exact per-classification totals; eligibility; tool data unchanged. Refuses to run on a real home |

## Privilege note

Root ignores permission bits, so permission tests print `skipped` when run as root. They were
verified by running the compiled test binaries as `nobody` (`setpriv --reuid=65534`). CI
runners are non-root.

## Not yet covered

Windows junctions and reparse points, Windows long paths, macOS TCC-protected folders,
cross-volume behaviour (needs a second mount), disk-full during a move, app memory on GPU
hardware, and screen readers.

## Running

`scripts/check.sh` runs all gates. `--integration` adds the end-to-end tests, `--deps` the
dependency scan.

## Note on PUB_CACHE in end-to-end runs

The Flutter tool needs the real `PUB_CACHE`, and the app inherits it, so end-to-end detection
and cleanup previews may also *inventory* the toolchain's pub cache. That is read-only and
only measures sizes. The tests assert only on tools built in the fake home, and never select
anything outside it.
