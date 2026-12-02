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
| FR-01 | Application discovery: Claude Code, Cursor, Codex; standard paths per OS; env-var overrides; versions where derivable; confidence; inaccessible/link locations reported; links never followed | **Done** (Linux verified; macOS/Windows path logic unit-tested only). Custom user-added paths: Planned |
| FR-02 | Storage scanning: user-selected directory, streaming, bounded concurrency, progress, cancellation, partial results, permission/vanished handling, logical + allocated size, no symlink/reparse/mount crossing | **Done** (Linux); Windows reparse handling Unverified; Windows allocated size not reported yet |
| FR-03 | Storage analysis: largest files and directories, top-level breakdown | **Done** |
| FR-03 | Aggregation by application and classification | **Done** |
| FR-03 | Duplicate detection | Planned |
| FR-04 | Dashboard: total analysed, recent scans | **Done** |
| FR-04 | Reclaimable / needs review / protected / unknown split | **Done** for detected tools' data, from the latest completed detection |
| FR-04 | Storage trends | **Done**: Overview trend line and Insights, from completed runs only |
| FR-05 | Cleanup preview: exact paths, tool and detector, classification and reason, files and bytes, method, recovery, consequences, running-process conflicts, permission and volume limits, individual exclusions; primary action "Review cleanup" | **Done** (Linux) |
| FR-06 | Execution: approval check, revalidation of classification, identity, boundaries, permissions and processes, unchanged-since-preview, move, verify, persist | **Done** (Linux); Windows blocked |
| FR-07 | Quarantine: same-filesystem atomic moves; restore without overwrite (individual and batch); interrupted-operation handling; quarantine-unavailable explained; "not a backup" stated | **Done** (Linux). Cross-volume copy: not implemented (blocked instead) |
| FR-08 | History: scan sessions, errors, detection runs | **Done**. Cleanup/quarantine history Planned |
| FR-09 | Custom rules (protect, or review-only; never disposable); scheduled read-only scans; no scheduled or background cleanup | **Done** (Linux) |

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

## Phase 2 acceptance

> Detect Claude Code, Cursor and OpenAI Codex. Classify every resource with an explanation,
> using versioned manifests and protected-data policies.

**Met on Linux.** Evidence: `crates/prohori_discovery/tests/detectors.rs` (layouts, overrides,
links, per-OS paths), `prohori_classifier` exhaustive guard tests, engine tests (classify,
measure, persist, cancel, recover), `integration_test/discovery_flow_test.dart` (real app against a
fake home). Evidence sources: [`DETECTORS.md`](DETECTORS.md).

## Phase 3 acceptance

> Cleanup preview, explicit approval, revalidation, quarantine, restore, operation journal and
> restart recovery.

**Met on Linux.** Evidence: `prohori_quarantine` tests (TOCTOU, links, conflicts, confinement),
`prohori_cleanup` tests (offer rules, blockers, approval rules, revalidation),
`cleanup_engine` tests (full cycle, one-shot approvals, change after approval, cancellation,
every reconciliation state), Flutter widget tests, and `integration_test/cleanup_flow_test.dart`
(the real app quarantines and restores synthetic data in a fake home).

## Phase 4 acceptance

> Flutter/Dart, Android Studio/Gradle, Node.js package managers, Docker via supported
> interfaces, Ollama and LM Studio inventory.

**Met on Linux**, within documented evidence. npm, pnpm (via `PNPM_HOME`), Yarn (modern), the
Dart pub cache, Gradle, the Android SDK, emulators and Android Studio, Ollama and LM Studio
are detected and classified (`docs/product/DETECTORS.md`). Docker is a read-only `docker
system df` inventory. Local models and Docker storage are never offered for cleanup.
Evidence: `crates/prohori_discovery/tests/ecosystem.rs`, `prohori_adapters` tests,
`integration_test/discovery_flow_test.dart` (per-tool totals in a fake home).

Not covered: project-level `node_modules` and build outputs (use Explorer), Yarn classic,
custom npm cache locations, Docker Desktop disk images.

## Phase 5 acceptance

> Storage history, trend insights, custom rules, scheduled scans, reports, detector SDK design.

**Met on Linux.** Insights (chart plus table, per-tool and per-folder change), the Overview
trend, user rules (ADR-0014), a read-only scheduler (ADR-0015), clipboard reports with
redaction, and `docs/architecture/DETECTOR_SDK.md` (design only). Evidence: classifier overlay
tests, rule validation and late-protect-rule tests, scheduler and report tests, Flutter
`phase5_test.dart`, and the detection e2e (history plus redacted report).

Not covered: OS-level background scheduling and system notifications (by design), and report
files (clipboard only).

## Phase 6 acceptance

> Security review, performance benchmarks, signed packages and installers, accessibility
> review, documentation and release checklist.

**Partly met; Linux only.**
- **Met:**
  - Security review with two fixes (`docs/security/SECURITY_REVIEW.md`), dependency scan in CI.
  - Benchmarks (`docs/testing/PERFORMANCE.md`): launch 1.6 s, idle CPU 0 %, zero network
    sockets, scanner 1M files in 0.70 s warm.
  - Accessibility tests on all pages in both themes (`docs/testing/ACCESSIBILITY.md`).
  - Linux `.deb` and tarball built, installed, launched and removed; GPG signing verified with
    a throwaway key.
  - User guide, changelog, security policy and release checklist.
- **Not met:**
  - Memory is 354 MB under software rendering (aim < 250 MB); needs GPU hardware.
  - macOS and Windows packages: the workflow is written but has never run.
  - Real signing keys and the license are owner decisions.
  - No screen-reader pass.
  See `docs/release/RELEASE_CHECKLIST.md`.
