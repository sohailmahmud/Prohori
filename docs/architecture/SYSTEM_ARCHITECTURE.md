# System Architecture

```text
┌──────────────────────── Flutter desktop (apps/desktop) ────────────────────────┐
│ app/ shell + theme  ·  features/ overview, explorer, settings, planned         │
│ ScanController (ChangeNotifier)  ──uses──►  ProhoriEngine (abstract interface) │
│                                              └─ RustEngine (generated bridge)   │
└───────────────────────────────┬─────────────────────────────────────────────────┘
                                │ flutter_rust_bridge 2.13.0: typed async calls + Stream
┌───────────────────────────────▼──────── crates/prohori_bridge ─────────────────┐
│ api/scan.rs  (DTOs, exported fns)      engine.rs (orchestration, registry)     │
└──────┬──────────────────┬───────────────────────┬──────────────────────────────┘
       │                  │                       │
┌──────▼──────┐   ┌───────▼────────┐      ┌───────▼─────────┐
│  scanner    │──►│   analyzer     │      │   database      │──► prohori.sqlite3
│ (read-only) │   │ (bounded top-N)│      │ (migrations,    │    (metadata only)
└──────┬──────┘   └────────────────┘      │  scan history)  │
┌──────▼───────────┐                      └─────────────────┘
│ filesystem       │ root validation, no-follow metadata,
│  └ platform/     │ unix / windows / other adapters
└──────────────────┘
         all crates depend on prohori_core (contracts, errors, CancelToken)
```

## Runtime flow of a scan

1. UI calls `startScan(ScanRequest)` and receives a `Stream<ScanEvent>`.
2. `Engine::prepare_scan` validates options and the root (absolute, exists, directory, not a
   reparse point, listable). It canonicalises the root, inserts a `running` session row and
   registers a `CancelToken`. Validation errors surface as a stream error before any session
   row exists.
3. A dedicated thread runs `prohori_scanner::scan`. It emits `Started`, then `Progress` about
   every 100 ms, then `Completed(report)` or `Failed(message)`.
4. On completion the report is written in **one SQLite transaction**. If that write fails, the
   report is still delivered and carries a `persistence_warning`.
5. `cancelScan(id)` flips the token. If the Dart listener goes away, the next `emit` fails and
   the scan is cancelled automatically.
6. On startup, any session still `running` is marked `interrupted` (crash/quit reconciliation).

## Scanner design

- **Traversal:** iterative depth-first walk per subtree. Each directory listing is read fully and
  the handle closed before descending, so open file descriptors stay O(workers), not O(depth).
- **Concurrency:** the root's immediate subdirectories go into a shared queue consumed by
  `concurrency` worker threads (default `min(cpus, 8)`, max 16). One dominant subtree limits
  parallelism. Finer-grained work stealing is a known follow-up (see ADR-0004).
- **Memory:** bounded by pending sibling names along each worker's current path, fixed-size
  top-N heaps (default 50 files, 50 directories, 1,000 top-level children), a capped issue
  list (default 1,000), and a set of `(device, inode)` for files with `nlink > 1`. No full
  inventory is held.
- **Sizes:** logical size is the sum of file lengths (plus symlink lengths). Allocated size is
  `st_blocks × 512` on Unix and not reported on Windows yet. Directory inode blocks are not
  counted. Hard-linked files are counted once.
- **Never followed:** symlinks (counted as entries), Windows reparse points, and, by default,
  directories on another device (`st_dev` differs from the root).
- **Cancellation:** checked at every entry. Partially measured directories are not offered
  as "largest" and are marked `complete = false`. The report is `Cancelled` only if the cancel
  actually cut work short.

## Discovery flow

1. `start_discovery` builds a `DetectContext` from the process environment (home, XDG/AppData,
   `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, …) and inserts a `running` row in `discovery_runs`.
2. Each built-in detector for the current OS lists its documented locations (names and `lstat`
   only) and returns one `Resource` per direct child, each with a classification, risk,
   confidence and evidence.
3. `prohori_classifier::enforce` applies the safety guards (ADR-0007). Its result is
   authoritative.
4. Each resource is measured with the read-only scanner (directories) or `lstat` (files), with
   progress events per resource and cancellation between resources.
5. The report is persisted in one transaction. Only `completed` runs count as current, so a
   cancelled run never replaces the last complete picture.

## Cleanup flow

1. **Review:** `prepare_cleanup_preview` runs detection and the classifier live. It keeps only
   offerable items, computes blockers and fingerprints, and stores the preview in memory.
2. **Approve:** `execute_cleanup` validates the approval against that preview (one-shot,
   expiry, acknowledgements, not-a-backup), journals the operation, then runs on a background
   thread.
3. **Per item:** `validating` → `Planner::revalidate` → `executing` (slot journaled) →
   `QuarantineStore::move_in` → `verifying` → `quarantined`, or `skipped`/`failed` with a reason.
4. **Quarantine page:** restore (no overwrite, optional alongside) and typed-confirmation
   permanent delete.
5. **Engine start:** reconciliation of interrupted items (ADR-0011).

## Persistence

SQLite via `rusqlite` with bundled SQLite (identical behaviour on every OS), WAL journal,
`foreign_keys=ON`, versioned append-only migrations in `crates/prohori_database/migrations/`.
Timestamps are UTC epoch milliseconds. Tables: `schema_migrations`, `scan_sessions`,
`scan_entries` (top-level children, top files, top dirs), `scan_issues`, and (v2) `discovery_runs`,
`discovered_apps`, `discovered_locations`, `discovered_resources`, and (v3) `cleanup_operations`,
`cleanup_items`.

The database records **what was observed**. Nothing in it can authorise a filesystem change.
Later cleanup phases must revalidate against the live filesystem (see CLEANUP_SAFETY).

## Versions (verified 2026-11-28)

| Component | Version |
|---|---|
| Flutter / Dart | 3.50.1 stable / 3.14.0 |
| Rust | 1.97.0 (rust-toolchain.toml) |
| flutter_rust_bridge (crate, Dart, codegen) | 2.13.0 |
| rusqlite (bundled SQLite) | 0.43.0 |
| material_ui | as resolved in `pubspec.lock` |
| file_selector / path_provider | 1.1.0 / 2.1.6 |
