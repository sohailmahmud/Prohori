# Module Boundaries

| Crate / module | Owns | Must not |
|---|---|---|
| `prohori_core` | Contracts: `ScanOptions` (validated limits), `ScanProgress`, `ScanReport`, `EntrySummary`, `ScanIssue`, status/kind enums with stable string forms, `ProhoriError`, `CancelToken` | Touch the filesystem or database |
| `prohori_filesystem` | Root validation; `lstat`-style `EntryMeta` (kind, sizes, device, file id, link count, reparse flag); error → issue mapping; `platform/` adapters | Follow symlinks; open file contents; mutate anything |
| `prohori_analyzer` | `TopN` bounded heap; per-worker `Accumulator` with capped issues; deterministic ordering | Hold unbounded collections |
| `prohori_scanner` | Traversal, worker pool, progress, cancellation, totals | Any mutating API (enforced by `read_only_guard` test) |
| `prohori_database` | Connection setup, migrations, scan session lifecycle, report persistence and reload, interrupted-scan reconciliation | Store file contents; be used as authorisation for mutation |
| `prohori_bridge` | Bridge DTOs and exported functions (`api/`); `Engine` orchestration (`engine.rs`) | Contain filesystem logic beyond calling the crates above |
| `apps/desktop` | Presentation, input, approval UX, state | Perform filesystem traversal or mutation (only the native folder picker) |

## Contracts across the bridge

Exported functions (`crates/prohori_bridge/src/api/scan.rs`):

| Function | Kind | Notes |
|---|---|---|
| `init_engine(data_dir) -> EngineInfo` | async | Opens/migrates DB, reconciles interrupted scans |
| `start_scan(ScanRequest) -> Stream<ScanEvent>` | stream | Validation error is a stream error |
| `cancel_scan(session_id) -> bool` | sync | `false` if not running |
| `list_scans(limit) -> Vec<ScanSessionDto>` | async | newest first, limit capped at 1,000 |
| `load_scan(session_id) -> ScanReportDto` | async | rebuilds a stored report |
| `default_scan_concurrency() -> u32` | sync | |

DTOs are separate from core types (ADR-0003). Byte counts are `i64` and map to Dart `int`.

## Planned crates (added when implemented, not before)

`discovery` / detectors (Phase 2), `classifier` and `rules` (Phase 2/5), `cleanup` and
`quarantine` (Phase 3). Detectors will depend only on `prohori_core` contracts and
`prohori_filesystem`. They produce classified resources and can never call cleanup.
