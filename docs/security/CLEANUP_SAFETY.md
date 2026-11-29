# Cleanup Safety Policy

**No cleanup capability exists yet.** Classification is implemented (Phase 2); mutation rules bind Phase 3 and later.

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

## Mutation rules (Phase 3)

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

## Release gate

No cleanup feature ships unless tests show that no Protected or Unknown resource can reach the
verified-disposable queue, and that no operation can bypass approval.
