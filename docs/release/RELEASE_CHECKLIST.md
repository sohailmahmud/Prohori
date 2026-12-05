# Release Checklist

Status of release readiness for **0.1.0** as of 2026-11-30. Each line says whether it is
**done** (with evidence), **open**, or **blocked** on an owner decision.

## Release history

| Version | Date | Scope |
|---|---|---|
| 0.1.0 | 2026-12-03 | First public release, published by `.github/workflows/release.yml` from tag `v0.1.0`. Linux verified; macOS and Windows previews (cleanup off); all packages unsigned. Released at the owner's request with B-2, B-3 and B-4..B-7 still open. |
| 0.1.1 | 2026-12-05 | Adds the Windows installer (Inno Setup). Published from Actions › Release › Run workflow (tag `v0.1.1`, commit `4460c6d`). Windows files unsigned until SignPath is approved and configured (`docs/release/CODE_SIGNING.md`). |

## Blockers (to resolve before a fully supported release)

| # | Item | State | Notes |
|---|---|---|---|
| B-1 | Choose a license and add `LICENSE` | **Done** (2026-12-02) | Apache-2.0, chosen by the owner; the project will be a public open-source product. `LICENSE`, `NOTICE`, crate metadata, the `.deb` copyright file and third-party notices (`scripts/third_party_licenses.py`, shown in Settings) are in place. |
| B-2 | Real maintainer identity in the Debian control file | **Open** | `scripts/package_linux.sh` uses the placeholder `maintainers@prohori.invalid`. Set `PROHORI_MAINTAINER` (or the `PROHORI_MAINTAINER` repository variable for the release workflow). |
| B-3 | Signing keys | **Partly done** | Windows: SignPath signing is wired into `release.yml` and documented in `docs/release/CODE_SIGNING.md`; it activates once the SignPath Foundation approves the project and the `SIGNPATH_*` settings exist. macOS: Developer ID certificate and notary key still needed. Linux: GPG key still needed. |
| B-4 | macOS and Windows builds | **Partly done** | Since 2026-12-02 CI builds the app and passes every Rust and Flutter test on both. Still open: launch and verify the app by hand, run the end-to-end tests there, and run the release workflow. macOS cleanup is blocked until a process check exists; Windows cleanup is blocked entirely (see `docs/platform/PLATFORM_SUPPORT.md`). |
| B-5 | Memory on real GPU hardware | **Open** | 354 MB RSS measured under Mesa software rendering (aim: < 250 MB). Measure with `scripts/bench_app.sh` on a machine with a GPU. See `docs/testing/PERFORMANCE.md`. |
| B-6 | Independent review of `prohori_quarantine` | **Open** | The only crate that changes files. Review by someone other than its author. |
| B-7 | Screen-reader pass | **Open** | Automated semantics and contrast checks pass; no Orca/VoiceOver/Narrator session has been done. See `docs/testing/ACCESSIBILITY.md`. |

## Open-source launch (before making the repository public)

| # | Item | State | Notes |
|---|---|---|---|
| L-1 | Public contact for Code of Conduct reports | **Open: owner** | Replace the placeholder in `CODE_OF_CONDUCT.md` with an address or method you are willing to publish. |
| L-2 | Enable GitHub private vulnerability reporting | **Open: owner** | `SECURITY.md` and the issue template link to it (Settings › Code security). |
| L-3 | Make the repository public | **Open: owner** | Settings › General › Danger zone. Everything in history becomes public, including merge-commit author emails; enable "Keep my email addresses private" in GitHub settings for future merges. |
| L-4 | Protect `main` | **Open: owner** | Require pull requests and passing checks before merging. |
| L-5 | Windows CI | **Done** | Tests made portable (host-OS environments, path separators, CRLF-safe notices); Unix-only simulations gated with a Windows refusal test. All Windows jobs pass. |
| L-6 | macOS CI runner | **Done** | `macos-14` is no longer offered; CI uses `macos-latest`. Jobs can be cancelled when GitHub has no free macOS runner; re-run them. |
| L-7 | License files, notices, contributor docs, templates, Dependabot | **Done** | `LICENSE`, `NOTICE`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1), issue and PR templates, `.github/dependabot.yml`. |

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

## Release steps

1. Bump `version:` in `apps/desktop/pubspec.yaml` and `version` in `Cargo.toml`
   (`[workspace.package]`); add the `CHANGELOG.md` entry and `docs/release/notes/v<version>.md`.
2. Update the README's download buttons and links (top of `README.md`, and the file names in
   *Installation* and *For teams and organizations*) to the new version's file names. Drop
   `-unsigned` from Windows names once SignPath signing is active.
3. Run `scripts/check.sh --integration --deps` on Linux and the Rust tests as an unprivileged
   user (see `CLAUDE.md`); merge only with CI green on all platforms.
4. Start **Actions › Release › Run workflow** on `main` with tag `v<version>`. It runs every gate,
   builds all platforms, creates the tag on the commit it built and publishes the release with
   `SHA256SUMS`. With SignPath configured, approve the two signing requests in SignPath.
5. Check the published files: `SHA256SUMS`, and signatures where configured
   (`Get-AuthenticodeSignature` / `signtool verify /pa`, `codesign -dv --verify`, `gpg --verify`).
6. Install each package on a clean machine; launch; run one scan; quit; uninstall.
7. Date the `CHANGELOG.md` entry and add the version to *Release history* above.
