# Security Review: Phase 6

**Date:** 2026-11-30 · **Scope:** the whole repository at the Phase 5 head · **Platform verified:** Linux

## Method
1. **Dependencies:** `scripts/osv_scan.py` checks every locked crate (`Cargo.lock`) and pub
   package (`apps/**/pubspec.lock`) against [OSV.dev](https://osv.dev), which includes RustSec
   and GitHub advisories. The scanner was checked against known-vulnerable versions
   (`smallvec 1.6.0` → RUSTSEC-2021-0003, `time 0.1.43` → RUSTSEC-2020-0071,
   `http 0.13.2` (pub) → GHSA-4rgh-jx4f-qfcq).
   The usual RustSec database lives on GitHub, which this build environment cannot reach.
2. **Manual review**, against `THREAT_MODEL.md`, of every path that changes files, crosses the
   FFI boundary, runs a process, touches SQL, or runs unattended: `prohori_quarantine`,
   `cleanup_engine`, `rules_engine`, `scheduler`, `prohori_adapters`, `prohori_database`, the
   bridge API surface, and the Dart engine layer.
3. **Existing guards re-run:** source guards (scanner, discovery, classifier, cleanup planner,
   scheduler, adapters), the exhaustive classifier monotonicity test, and the TOCTOU tests.

## Results

### Dependencies
237 locked packages (109 crates, 128 pub): **no known vulnerabilities** (2026-11-30). CI now runs
the scan (`.github/workflows/ci.yml`, job `dependency-scan`), as does
`scripts/check.sh --deps`.

### Findings fixed in this phase

| # | Severity | Finding | Fix |
|---|---|---|---|
| S-1 | Medium | The "one mutating operation at a time" lock was released by hand on some paths. If the cleanup worker thread failed to start after approval, or `self.db()` failed after the lock was taken, restore and permanent delete stayed blocked until restart. | The lock is an RAII guard returned by `acquire()` and owned by the approved job, so it is released on every path. Test: `an_approved_job_that_never_runs_releases_the_lock` |
| S-2 | Medium | The data directory (database and quarantine parent) was created with default permissions, typically world-readable. The database records paths and folder names. | `prohori_quarantine::secure_private_dir` creates it owner-only (0700) on Unix and refuses a link. Test: `data_directory_is_owner_only`. The quarantine store was already 0700 |

### Reviewed, no change needed
- **SQL:** all user-supplied values (rule paths, notes, settings) are bound parameters.
  Formatted SQL fragments come only from internal constants or enum strings.
- **FFI inputs:** scan roots validated (absolute, canonical, directory); rules validated
  (ADR-0014); schedule roots absolute and capped at 20; preview ids range-checked; permanent
  delete requires the exact `DELETE` confirmation in Rust, not only in the UI.
- **CLI adapter:** fixed read-only arguments, absolute executable, no shell, environment
  allowlist, 1 MiB output cap, timeout (ADR-0013).
- **Scheduler:** can only start detection and scans (source guard).
- **Reports:** no user notes; redacted mode verified to contain no paths. Clipboard only.
- **No network** in the app: verified at runtime in `docs/testing/PERFORMANCE.md` (strace).

### Accepted residual risks
| Risk | Why accepted |
|---|---|
| Restore follows intermediate directories of the original path. A process running as the same user could redirect a restore by swapping a parent directory for a link. | Needs same-user code execution, which could already read or delete the data directly. The final component is opened `O_NOFOLLOW`, the restore never overwrites, and the data is moved, not destroyed |
| Permanent delete checks identity, then calls `remove_dir_all` on a path inside the 0700 store. | Same-user only; std `remove_dir_all` is symlink-race hardened |
| `docker` is resolved from the user's `PATH`, so a malicious `docker` earlier on `PATH` would run. | Same trust as typing `docker` in a terminal. Only on explicit request, read-only arguments, no shell |
| Windows: no ACL hardening of the data directory; identity-verified operations are not implemented (cleanup is blocked). | Windows is unverified and cleanup is unavailable there |

## Open items before a public release
- Run the dependency scan and the full test suite on macOS and Windows CI.
- An independent review of `prohori_quarantine` by someone other than its author.
