# Product Requirements

Source brief: [`MASTER_PROMPT.md`](MASTER_PROMPT.md). This document tracks scope and status.

Status legend: **Done** = implemented and tested on Linux · **Unverified** = implemented, not
yet run on that platform · **Planned** = not implemented.

## Positioning

Prohori is a developer-first storage manager. It explains which tool owns each piece of
storage, why it exists, whether it can be regenerated, and whether removing it could break a
workflow. Then it lets the user reclaim space with reversible, explicitly approved
operations. It is not a generic PC cleaner.

## Non-negotiables

Offline, no account, no telemetry. No autonomous or background deletion. Unknown and protected
data are never cleanup-eligible. Detectors classify, never delete. The Rust core is the only
component allowed to validate or mutate the filesystem. See
[`../security/CLEANUP_SAFETY.md`](../security/CLEANUP_SAFETY.md).

## Functional requirements

| ID | Requirement | Status |
|---|---|---|
| FR-01 | Application discovery (Claude Code, Cursor, Codex first) | Planned, Phase 2 |
| FR-02 | Storage scanning: user-selected directory, streaming, bounded concurrency, progress, cancellation, partial results, permission/vanished handling, logical + allocated size, no symlink/reparse/mount crossing | **Done** (Linux); Windows reparse handling Unverified; Windows allocated size not reported yet |
| FR-03 | Storage analysis: largest files and directories, top-level breakdown | **Done** |
| FR-03 | Aggregation by application / category; duplicate detection | Planned (needs FR-01) |
| FR-04 | Dashboard: total analysed, recent scans | **Done** |
| FR-04 | Reclaimable / protected / unknown split | Planned. Shown as explicitly unavailable, never estimated |
| FR-04 | Storage trends | Planned, Phase 5 |
| FR-05 | Cleanup preview | Planned, Phase 3 |
| FR-06 | Cleanup execution with revalidation | Planned, Phase 3 |
| FR-07 | Quarantine and restore | Planned, Phase 3 |
| FR-08 | History: scan sessions, errors | **Done** (scans). Cleanup/quarantine history Planned |
| FR-09 | Rules and scheduled scans | Planned, Phase 5 |

## Milestone 01 acceptance

> A user launches Prohori, selects a directory, starts a scan, sees real-time progress, can
> cancel it, and receives a report of the largest files and directories. No file is changed.

**Met on Linux.** Evidence: `integration_test/scan_flow_test.dart` drives the real UI and engine
against a fixture, checks exact sizes and history persistence, and asserts the fixture is
unchanged. `crates/prohori_scanner/tests/scan.rs` covers cancellation, progress and
read-only behaviour.

## Explicitly out of scope (MVP)

Cloud sync/accounts, remote management, registry cleaning, uninstallation, autonomous cleanup,
automatic deletion of AI conversation history or local models, direct deletion of Docker's
internal storage.
