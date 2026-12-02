# ADR-0009: Quarantine with handle-relative, identity-verified moves

**Status:** Accepted · 2026-11-29

## Context
Cleanup is the first mutation. The brief requires preferring same-filesystem atomic moves,
defending against TOCTOU, symlink and directory-replacement attacks, and never treating
canonical path strings as proof of identity.

## Decision
- **One mutating crate.** `prohori_quarantine` is the only crate that moves or deletes user
  data. Other crates have source-guard tests. The engine calls only `move_in`, `restore` and
  `purge`.
- **Move, never delete.** Cleanup renames the item into
  `<data dir>/quarantine/op-<op>-item-<item>/payload`, next to `ORIGINAL_PATH.txt`. The store is
  created owner-only (0700). Slot names come from journal ids, never from user paths.
- **Same volume only.** An item on a different device from the store is blocked. There is no
  cross-volume copy and no permanent-delete fallback in this version.
- **Handle-relative on Unix** (via `rustix`, a safe wrapper; `unsafe` stays denied):
  1. Open the source's parent with `O_DIRECTORY|O_NOFOLLOW` and `fstat` it. It must be the
     parent validated at preview (device+inode).
  2. `statat(parent_fd, name, NOFOLLOW)` must equal the validated identity, *including mtime*.
  3. Rename with `RENAME_NOREPLACE` (Linux `renameat2`, macOS `renameatx_np`) into a fresh slot
     opened the same way.
  4. `statat` the payload. If it is not the validated object, rename it back and fail.
- **Restore** never overwrites (no-replace rename and a pre-check). A missing parent or an
  occupied target is a conflict. "Restore alongside" uses `<name>.prohori-restored-<secs>`.
- **Permanent deletion** is limited to slots directly inside the store, requires matching
  identity, and uses std `remove_dir_all` (symlink-race hardened since CVE-2022-21658). The UI
  requires typing `DELETE`, and the engine rejects any other confirmation.
- **Windows**: identity APIs are not implemented, so all cleanup is blocked there.

## Consequences
Cleanup never frees space by itself: quarantined data still uses disk until the user deletes it
permanently. Prohori never purges automatically.
