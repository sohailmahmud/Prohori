# ADR-0014: User rules: protect, or review-only

**Status:** Accepted · 2026-11-30

## Context
FR-09: "Custom rules default to review-only". Product principles: unknown data is never
cleanup-eligible, protected data stays protected even if a detector errs, and nothing is
deleted without explicit approval.

## Decision
Two kinds of rule only, enforced by a database `CHECK` (`kind IN ('protect','review')`):

- **Protect** (any absolute path, no `..`): every resource at, under, *or containing* the path
  becomes Protected. A resource that contains a protected folder can't be moved without moving
  that folder too.
- **Review** ("review-only"): the folder itself is reported as a low-risk *Needs review* item,
  with evidence kind `user_rule` and category `user_selected`. It is never verified-disposable,
  is never preselected, needs per-item acknowledgement, and goes through the normal preview,
  approval and revalidation.

Review rules are refused when they are added, and protected again on every run by
`apply_user_rules`, if the path:
- is not strictly inside the home folder, or is home itself;
- doesn't exist, or is a link or special file;
- passes through a credential-like name (`.ssh`, `.git`, `.env*`, …);
- overlaps another rule, or any resource a detector already classifies.

The classifier's content check also applies, so a protected-looking name inside raises the
risk to medium and the folder is not offered.

**One classification path.** `discover_classified` (detect → `enforce` → `apply_user_rules`)
is used by detection, cleanup preview and revalidation. Rules are **re-read immediately before
each item moves**: a protect rule added after approval still stops the move, and a deleted
review rule drops its item.

## Consequences
Users can make Prohori more conservative freely, and less conservative only for folders inside
their home folder that no tool's rules cover, always with review. Tested: classifier overlay
(monotonic), engine validation, a late protect rule stopping an approved move, and a review
rule's quarantine round trip.
