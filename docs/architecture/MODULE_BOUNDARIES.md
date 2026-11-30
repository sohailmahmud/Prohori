# Module Boundaries

| Crate / module | Owns | Must not |
|---|---|---|
| `prohori_core` | Contracts: `ScanOptions` (validated limits), `ScanProgress`, `ScanReport`, `EntrySummary`, `ScanIssue`, status/kind enums with stable string forms, `ProhoriError`, `CancelToken` | Touch the filesystem or database |
| `prohori_filesystem` | Root validation; `lstat`-style `EntryMeta` (kind, sizes, device, file id, link count, reparse flag); error → issue mapping; `platform/` adapters | Follow symlinks; open file contents; mutate anything |
| `prohori_platform` | Home/config/data/cache resolution from an injectable `Environment`; target-OS-aware path validation; read-only process probe (`/proc` on Linux) | Mutate; read process memory or environments; guess a missing home |
| `prohori_discovery` | `Detector` trait, `DetectorManifest`, declarative rule engine, built-in Claude Code / Codex / Cursor detectors | Read file contents, follow links, run commands, mutate (enforced by `read_only_guard`); decide eligibility |
| `prohori_classifier` | Authoritative, monotonic safety guards; `cleanup_eligible` only via `Resource` | Promote any classification; mutate |
| `prohori_cleanup` | Preview (offer rules, blockers, fingerprints), approval validation, revalidation | Mutate anything (source guard) |
| `prohori_quarantine` | **The only mutating crate**: identity checks, handle-relative move-in, restore without overwrite, confined purge, slot inspection | Act outside its store except the single validated move-in / restore target |
| `prohori_adapters` | Read-only official-CLI adapters (`docker system df`): absolute executable, fixed args, env allowlist, timeout, output cap | Run mutating commands, use a shell, accept user arguments |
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
| `start_discovery() -> Stream<DiscoveryEvent>` | stream | detect → classify → measure → persist |
| `cancel_discovery(run_id) -> bool` | sync | |
| `latest_discovery() -> Option<DiscoveryReportDto>` | async | latest *completed* run only |
| `prepare_cleanup_preview() -> CleanupPreviewDto` | async | live detection; preview kept in engine memory for 15 min |
| `execute_cleanup(CleanupApprovalDto) -> Stream<CleanupEvent>` | stream | approval errors are stream errors; nothing moved |
| `cancel_cleanup(op_id) -> bool` | sync | between items only |
| `list_quarantine()`, `restore_quarantined(ids, policy)`, `purge_quarantined(ids, "DELETE")` | async | one mutating action at a time |
| `docker_disk_usage() -> DockerUsageDto` | async | on request only; never mutates |
| `storage_history(limit)`, `build_report(redact)` | async | measured, completed runs only; report text for the clipboard |
| `get_schedule()`, `set_schedule(hours, roots)` | async | read-only scheduler settings |
| `list_user_rules()`, `add_user_rule(path, kind, note)`, `delete_user_rule(id)` | async | review rules validated; refusals return a reason |

DTOs are separate from core types (ADR-0003). Byte counts are `i64` and map to Dart `int`.

## Planned crates (added when implemented, not before)

`rules` (Phase 5). Detectors depend only on
`prohori_core`, `prohori_filesystem` and `prohori_platform`, and can never call cleanup.
