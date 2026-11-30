# Release Checklist

Status of release readiness for **0.1.0** as of 2026-11-30. Each line says whether it is
**done** (with evidence), **open**, or **blocked** on an owner decision.

## Blockers (must be resolved before any public release)

| # | Item | State | Notes |
|---|---|---|---|
| B-1 | Choose a license and add `LICENSE` | **Blocked: owner decision** | No license means nobody may legally redistribute. Packages must not be published until this is set. |
| B-2 | Real maintainer identity in the Debian control file | **Open** | `scripts/package_linux.sh` uses the placeholder `maintainers@prohori.invalid`. Set `PROHORI_MAINTAINER` (or the `PROHORI_MAINTAINER` repository variable for the release workflow). |
| B-3 | Signing keys | **Open** | Linux: GPG key (`LINUX_GPG_PRIVATE_KEY`, `LINUX_GPG_KEY_ID`). macOS: Developer ID certificate and notary API key. Windows: Authenticode certificate. Secret names are in `.github/workflows/release.yml`. Signing was verified on Linux with a throwaway key only. |
| B-4 | macOS and Windows builds | **Open: never built** | The release workflow jobs exist but have never run. macOS cleanup is blocked until a process check exists; Windows cleanup is blocked entirely (see `docs/platform/PLATFORM_SUPPORT.md`). Do not ship either until its CI job and the full test suite pass there. |
| B-5 | Memory on real GPU hardware | **Open** | 354 MB RSS measured under Mesa software rendering (aim: < 250 MB). Measure with `scripts/bench_app.sh` on a machine with a GPU. See `docs/testing/PERFORMANCE.md`. |
| B-6 | Independent review of `prohori_quarantine` | **Open** | The only crate that changes files. Review by someone other than its author. |
| B-7 | Screen-reader pass | **Open** | Automated semantics and contrast checks pass; no Orca/VoiceOver/Narrator session has been done. See `docs/testing/ACCESSIBILITY.md`. |

## Done (Linux)

| Item | Evidence |
|---|---|
| Security review, two fixes | `docs/security/SECURITY_REVIEW.md` (S-1 lock leak, S-2 owner-only data dir) |
| Dependency scan, no known vulnerabilities | `scripts/osv_scan.py`, CI job `dependency-scan` |
| Performance: launch < 3 s, idle CPU 0 %, zero network sockets | `docs/testing/PERFORMANCE.md`, `scripts/bench_app.sh` |
| Scanner: 1M files in 0.70 s warm / 3.01 s cold, 3 MiB peak, cancel in 53 ms | `crates/prohori_scanner/examples/bench_scan.rs` |
| Accessibility: all 8 pages, both themes, labels and contrast; keyboard reachability of cleanup | `apps/desktop/test/accessibility_test.dart`, `docs/testing/ACCESSIBILITY.md` |
| Linux tarball and `.deb`, with checksums and optional GPG signatures | `scripts/package_linux.sh`; installed with `dpkg -i`, launched, data dir mode 0700, purged cleanly |
| App icon on all three platforms | `packaging/icons/` |
| User guide, changelog, security policy | `docs/user/USER_GUIDE.md`, `CHANGELOG.md`, `SECURITY.md` |

## Release steps (once the blockers are resolved)

1. Update `version:` in `apps/desktop/pubspec.yaml` and the `CHANGELOG.md` heading.
2. Run `scripts/check.sh --integration --deps` on Linux; confirm CI is green on all platforms.
3. Run the Rust tests as an unprivileged user to cover permission tests (see `CLAUDE.md`).
4. Run `scripts/bench_app.sh` on target hardware and record the results.
5. Run the **Release artifacts** workflow (Actions → manual dispatch) with signing secrets set.
6. Download the artifacts; verify `SHA256SUMS` and signatures (`gpg --verify`, `codesign -dv --verify`,
   `spctl -a -vv`, `signtool verify /pa`).
7. Install each package on a clean machine; launch; run one scan; quit; uninstall.
8. Tag the commit `v<version>` and publish the release with the checksums.
