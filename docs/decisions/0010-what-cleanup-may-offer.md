# ADR-0010: What cleanup may offer, and what blocks it

**Status:** Accepted · 2026-11-29

## Decision
**Offered:** `VerifiedDisposable` (preselected), and `ReviewRequired` with **low** risk (never
preselected; each needs its own "I have reviewed this" acknowledgement). Never offered:
`Protected`, `Unknown`, and review items with medium or higher risk (for example Claude Code's
installer `versions/` and running-session markers, or Codex `packages/`). This is enforced in
`prohori_cleanup::offerable`, re-checked at approval, and enforced again by a database `CHECK`
constraint on journaled items.

**Blockers.** These make an item unapprovable:
- **The owning tool is running.** On Linux, `/proc` comm/argv for the same user. If the check
  is unavailable (other OSes), the item is blocked.
- **Identity can't be verified,** or the item isn't a plain file or folder.
- **Different volume** from the quarantine.
- **Can't be moved** with the user's permissions (write+search on the parent; write on a folder
  itself).
- **Not fully measurable,** for example unreadable parts, or links or special files inside.

**Preview** is built from live detection plus classification, never from history. It records a
fingerprint for each item: identity, mtime, parent identity, bytes and file count. It lives
only in engine memory.

**Approval** is one-shot (consumes the preview), expires after 15 minutes, names exact items,
must include acknowledgements for review items, and must confirm "quarantine is not a backup".

**Revalidation** happens immediately before each move: tool not running, same detector version,
same classification from a fresh detection plus classifier run, same fingerprint. Anything
else skips the item with a reason.

## Consequences
With Claude Code open, nothing of Claude Code's can be cleaned. That is deliberate. Today the
practical reclaimable set is small, as ADR-0006 explains.
