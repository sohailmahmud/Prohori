# Cleanup Safety Policy

**Cleanup is implemented (Phase 3), verified on Linux.** Everything below is enforced in code and covered by tests. Cleanup never deletes: approved items move to a quarantine and can be restored.

## Classification

| Class | Meaning | Policy |
|---|---|---|
| Protected | Credentials, user/project data, sessions, configuration, models, databases | Never cleanup-eligible |
| Unknown | Ownership or purpose not established | Inspection only. **Default for everything** |
| Review required | Possibly regenerable, impact uncertain | Explicit per-item review and approval |
| Verified disposable | A versioned detector has verified it is regenerable | May be offered for approved cleanup |

A folder named `cache`, `temp` or `build` is not evidence. Classification comes from a detector
with versioned, platform-specific evidence. Anything unverified stays Unknown.

Protected by default: source and Git repos, lockfiles and config, AI conversations/sessions/
context, credentials/SSH keys/env files, databases and documents, preferences, local AI
models, Android emulators/SDKs, Docker volumes, and anything ambiguous.

## Implemented classification safeguards (Phase 2)

- Detector rules cite evidence; undocumented names are Unknown ([DETECTORS.md](../product/DETECTORS.md)).
- Classifier guards are monotonic and authoritative ([ADR-0007](../decisions/0007-classifier-safety-guards.md)).
- `cleanup_eligible` is true only for `VerifiedDisposable`, and is computed in Rust.
- Stored classifications are `CHECK`-constrained. An unrecognised value reads back as Protected.

## User rules (Phase 5)

- **Protect** rules can be added anywhere and only increase protection, including for items
  that *contain* the protected path.
- **Review** rules are review-only: low-risk Needs review, acknowledged per item, never
  disposable. They are refused when they overlap tool-classified data, pass through
  credential-like names, point at or outside home, or are links (ADR-0014).
- Rules are re-read immediately before every move.
- Scheduled runs are read-only. No scheduled or background cleanup exists (ADR-0015).

## Mutation rules (Phase 3, implemented)

1. Only the Rust core mutates. Detectors and the UI cannot.
2. The only trigger is an explicit user approval of a specific preview. Nothing runs in the
   background or on a schedule.
3. Before every item: revalidate classification, path boundary and file identity. Confirm it is
   unchanged since preview (identity, size, mtime). Check for locks/running processes.
   **A stale preview never authorises mutation of a changed or replaced file.**
4. Prefer quarantine (same-filesystem atomic rename) over deletion. Cross-volume quarantine
   copies and verifies before removing the original. Restore never overwrites silently.
5. Record each operation as a state machine:
   `PENDING → VALIDATING → EXECUTING → VERIFYING → COMPLETED`, with `FAILED`,
   `PARTIALLY_COMPLETED`, `CANCELLED`, `RECOVERY_REQUIRED`. Reconcile against the real
   filesystem after restart.
6. No database row alone authorises mutation.
7. Quarantine is not a backup, and the UI must say so.

## How the rules are enforced

| Rule | Where |
|---|---|
| Only Rust mutates; only one crate | `prohori_quarantine` (ADR-0009); source guards in scanner, discovery, classifier and cleanup crates |
| Only explicit approval of a specific preview; never in the background | `validate_approval`: one-shot, 15-minute expiry, exact item ids, per-item acknowledgement for review items, "not a backup" confirmation (ADR-0010). No scheduler can call it |
| Revalidate immediately before mutation | `Planner::revalidate` + `move_in` identity, parent and mtime checks under a held directory handle |
| Stale preview never authorises a changed item | Fingerprint comparison (identity, mtime, bytes, file count); tested |
| Quarantine over deletion; restore never overwrites | ADR-0009; same volume only, otherwise blocked |
| State machine and restart reconciliation | ADR-0011 |
| No database row alone authorises mutation | Execution needs an in-memory preview plus live revalidation; journal rows only *record* |
| Protected/Unknown never cleanup-eligible | `offerable()`, approval check, and a DB `CHECK` on `cleanup_items.classification` |
| Quarantine is not a backup | Stated in the confirmation dialog (required tick) and on the Quarantine page |

## Release gate

No cleanup feature ships unless tests show that no Protected or Unknown resource can reach the
verified-disposable queue, and that no operation can bypass approval.
