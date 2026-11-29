# ADR-0007: Classifier safety guards are monotonic and authoritative

**Status:** Accepted · 2026-11-29

## Decision
`prohori_classifier::enforce` runs on every detector finding before it is measured, stored or
shown. It can only move a classification toward safety:
`VerifiedDisposable → ReviewRequired → Unknown → Protected`.

1. **Protected names** (credentials, keys, VCS directories, database files such as `.sqlite` and
   `.vscdb`) become Protected, whatever the detector said. This satisfies "protected data must
   remain protected even if a detector misidentifies it."
2. **Evidence bar:** `VerifiedDisposable` requires official documentation, a source URL and high
   confidence.
3. **Type:** links and special files are never disposable.
4. **Contents:** a disposable directory gets a bounded walk (50,000 entries, depth 32, links not
   followed). Any protected name, link, junction, unreadable entry or limit overrun downgrades it.

`Resource::cleanup_eligible()` is the single source of truth, true only for
`VerifiedDisposable`. The database has `CHECK` constraints on classification values. An
unrecognised stored value is read back as Protected.

## Verification
An exhaustive test covers every combination of kind, classification, evidence kind and
confidence, and asserts the guards never lower the safety rank and never make
Unknown/Protected/Review items eligible. Engine tests show a secret planted inside the documented
`cache/` keeps it out of the reclaimable total.

## Consequences
The content check is a point-in-time observation. Phase 3 must revalidate immediately before any
mutation (CLEANUP_SAFETY rule 3). Classification is never authorisation.
