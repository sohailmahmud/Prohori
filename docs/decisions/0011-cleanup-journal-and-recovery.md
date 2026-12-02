# ADR-0011: Cleanup journal and restart recovery

**Status:** Accepted · 2026-11-29

## Decision
Filesystem moves and SQLite cannot share a transaction, so each step is journaled *before* it
happens (migration `0003_cleanup.sql`):

`pending → validating → executing (slot recorded) → verifying → quarantined`, with `skipped`,
`failed` and `recovery_required` for exits, and `restoring (target recorded) → restored` /
`purging → purged` for quarantine actions. Operations end as `completed`,
`partially_completed`, `failed`, `cancelled` or `recovery_required`, derived from their items.

At engine start, every item in a transitional state is reconciled against the disk:

| Journaled state | On disk | Result |
|---|---|---|
| pending / validating | — | skipped (nothing was moved) |
| executing / verifying | payload is the recorded object, original gone | quarantined |
| executing / verifying | original is the recorded object, no payload | skipped (empty slot removed) |
| restoring | payload still in slot | quarantined |
| restoring | target is the recorded object, no payload | restored |
| purging | no payload | purged |
| purging | payload remains | recovery_required (can be deleted again) |
| anything else | ambiguous | recovery_required, with both paths shown |

Only one mutating action (cleanup, restore or purge) runs at a time. Cancellation takes effect
between items and never interrupts a rename.

## Verification
`crates/prohori_bridge/src/cleanup_engine/tests.rs` constructs each interrupted state with real
files and checks reconciliation.
