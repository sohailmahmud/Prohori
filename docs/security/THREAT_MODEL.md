# Threat Model

Scope: Milestone 01 (read-only). Mitigations for mutation-time threats are listed as
**required before Phase 3** and are not implemented yet.

## Assets

User source code, credentials and tokens, AI agent sessions and context, local models,
application state. Also the integrity of Prohori's own history database, and user privacy
(which paths exist on the machine).

## Trust boundaries

1. Flutter UI ↔ Rust engine (in-process FFI). The UI is trusted but is not allowed to mutate files.
2. Rust engine ↔ filesystem. Filesystem contents and structure are **untrusted** and may
   change at any time.
3. Rust engine ↔ SQLite file in the user's data directory. Local, but may be corrupted or edited.

## Threats and mitigations

| Threat | M01 status | Mitigation |
|---|---|---|
| Symlink escape (scan leaves the chosen root) | Mitigated | `DirEntry::metadata` / `symlink_metadata` never follow; symlinks are counted, never entered. Tested with links to outside dirs, loops and broken links |
| Windows junctions / reparse points | Mitigated, **unverified on Windows** | `FILE_ATTRIBUTE_REPARSE_POINT` dirs are not entered |
| Crossing into other mounts / network shares | Mitigated (default on) | Device id must equal the root's on Unix. Windows: no volume check yet |
| Path traversal via user input | Mitigated | Root must be absolute; canonicalised; child paths built only from directory-listing names |
| Resource exhaustion (huge trees, deep nesting) | Mitigated | Iterative walk, closed handles, bounded heaps/issue list, capped options. Tested to depth 200 |
| Files vanishing / replaced during scan | Mitigated | Reported as `vanished`, scan continues. Churn test |
| Permission errors | Mitigated | Reported per path, directory marked incomplete, scan continues. Tested as an unprivileged user |
| Hard-link double counting inflating reclaimable numbers | Mitigated | `(dev, inode)` dedupe for `nlink > 1` |
| Database corruption / newer schema | Partially | Transactions, FK constraints, refuses newer schema versions. No automatic repair yet |
| Interrupted engine leaving inconsistent state | Mitigated | `running` → `interrupted` reconciliation at start |
| Sensitive data leakage | Mitigated | No network, no telemetry. File contents never read. Paths stored only locally |
| **TOCTOU: file replaced between preview and cleanup** | Required before Phase 3 | Revalidate identity (`dev`/`ino` or volume serial + file index, size, mtime) immediately before mutation. Prefer handle-relative operations (`openat`/`unlinkat`, Windows handle-based APIs) |
| **Directory swapped for symlink mid-operation** | Required before Phase 3 | Open parent dirs with `O_NOFOLLOW`/`O_DIRECTORY` and operate relative to the handle |
| Detector misidentifies protected data as disposable | Mitigated | Monotonic classifier guards: protected-name override, evidence bar, bounded content check (ADR-0007). Exhaustive test |
| Detector reads secrets (tokens in `~/.claude.json`, `auth.json`) | Mitigated | Detectors use names and `lstat` only. Source guard forbids `File::open`/`read_to_string`/`Command` |
| Symlinked tool directory pointing elsewhere | Mitigated | Link roots and children reported, not followed; documented-disposable names that are links become Unknown |
| Tests inspecting a developer's real AI data | Mitigated | All detection tests use fake homes. The end-to-end test refuses to run unless `HOME` is a `prohori-fake-home.*` temp dir |
| **Malicious detector manifest / imported config** | Mitigated for MVP | Built-in, compiled detectors only. No manifest loading, no shell execution |
| **Privilege escalation** | Policy | Never request elevation silently. User-level operations only |

## Residual risks (M01)

- Display paths are lossy for non-UTF-8 names. They are for display only and must never
  identify files for mutation.
- Windows behaviour is untested.
- The diagnostics view shows the database path. There is no diagnostic export, so no
  redaction is needed yet.
