# Threat Model

Scope: through Phase 3 (classified cleanup into quarantine). Mutation is implemented and verified on Linux only.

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
| TOCTOU: file replaced or modified between preview and cleanup | Mitigated (Unix) | Fingerprint revalidation; `statat` under a pinned parent handle with mtime; post-move identity check with automatic move-back. Tested (replaced, modified, nested change) |
| Directory or parent swapped for a symlink mid-operation | Mitigated (Unix) | Parent opened `O_DIRECTORY|O_NOFOLLOW` and `fstat`-matched; entry `statat` with `NOFOLLOW`; tested (symlink swapped in, symlinked parent, replaced parent) |
| Restore overwriting newer data | Mitigated | No-replace rename; conflict or "alongside" only. Tested |
| Permanent deletion escaping the store | Mitigated | Slot must be a direct, Prohori-named child of the store root; identity match; std `remove_dir_all` does not follow links. Tested |
| Crash mid-operation | Mitigated | Write-ahead journal plus startup reconciliation (ADR-0011). Tested per state |
| Moving data a running tool is using | Mitigated (Linux) | Process check at preview and again before each move; unavailable check ⇒ blocked |
| Stale or replayed approval | Mitigated | One-shot preview ids, 15-minute expiry, in-memory only |
| Windows cleanup | Not available | Blocked until handle-based identity is implemented and verified |
| Detector misidentifies protected data as disposable | Mitigated | Monotonic classifier guards: protected-name override, evidence bar, bounded content check (ADR-0007). Exhaustive test |
| Detector reads secrets (tokens in `~/.claude.json`, `auth.json`) | Mitigated | Detectors use names and `lstat` only. Source guard forbids `File::open`/`read_to_string`/`Command` |
| Symlinked tool directory pointing elsewhere | Mitigated | Link roots and children reported, not followed; documented-disposable names that are links become Unknown |
| Override variable pointing at `$HOME` makes a tool's rules classify the user's own folders | Mitigated | Roots at or above home are never inspected (ADR-0012). Tested for every override |
| Malicious or hijacked `docker` binary or arguments | Mitigated | Absolute PATH resolution (relative entries ignored), fixed read-only args, no shell, env allowlist, timeout, output cap (ADR-0013). Tested with fake binaries |
| Package cache containing secrets offered for cleanup | Mitigated | Content check on low-risk review folders raises risk (not offered) |
| User review rule used to sweep up protected data | Mitigated | Refused at entry and protected at every run if it overlaps tool data, credentials, home or links. Rules re-read before each move (ADR-0014) |
| Scheduled automation performing destructive actions | Mitigated | Scheduler can only start detection and scans; a source guard forbids references to file-changing code (ADR-0015) |
| Reports leaking private paths | Mitigated | Redacted mode removes every path and user-chosen name (tested). Reports go to the clipboard; no files written |
| Tests inspecting a developer's real AI data | Mitigated | All detection tests use fake homes. The end-to-end test refuses to run unless `HOME` is a `prohori-fake-home.*` temp dir |
| **Malicious detector manifest / imported config** | Mitigated for MVP | Built-in, compiled detectors only. No manifest loading, no shell execution |
| **Privilege escalation** | Policy | Never request elevation silently. User-level operations only |

## Residual risks (M01)

- Display paths are lossy for non-UTF-8 names. They are for display only and must never
  identify files for mutation.
- Windows behaviour is untested.
- The diagnostics view shows the database path. There is no diagnostic export, so no
  redaction is needed yet.
