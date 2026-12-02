# Contributing to Prohori

Thank you for helping. Prohori moves files on people's computers, so contributions are held to a
higher bar for safety than most desktop apps. Please read this page before opening a pull request.

By participating you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Ways to contribute

| Contribution | Where to start |
|---|---|
| Report a bug | Open an issue with the **Bug report** template |
| Report a safety or security problem | **Do not open an issue.** Report privately; see [SECURITY.md](SECURITY.md) |
| Support a new tool or location | Open a **Detector request** with an official source for every path |
| Improve docs, accessibility or translations of docs | Pull requests welcome |
| Port to macOS or Windows | See [Platform support](docs/platform/PLATFORM_SUPPORT.md) and the release checklist |

## Safety rules (non-negotiable)

These come from [`docs/security/CLEANUP_SAFETY.md`](docs/security/CLEANUP_SAFETY.md) and the
[architecture decision records](docs/decisions/). A pull request that breaks one will not be merged.

- **Only `prohori_quarantine` changes the filesystem.** Every other crate is read-only and
  guarded by source-guard tests (for example, `prohori_scanner`'s `read_only_guard` fails the
  build if mutating filesystem APIs appear). Never weaken a guard or add a delete or move path
  elsewhere.
- **Cleanup is quarantine**, never direct deletion, and always goes through preview → one-time
  approval → revalidation → journal. Nothing runs in the background.
- **Protected and Unknown data is never offered.** Classifier guards may only make an item
  safer.
- **Every detector path and classification needs a cited source** (official documentation).
  Community reports may protect data, never mark it disposable. Detectors never read file
  contents, and never inspect a root at or above the home folder.
- **User rules are protect or review-only.** There is no "disposable" rule.
- **No network, telemetry or accounts**, and no dependencies that phone home. Never show a
  number that was not measured: the UI shows measured values or an explicit "not available".
- **Tests never touch real user data.** Use temporary folders and synthetic fixtures; detection
  tests use fake home folders.
- **Don't claim a platform works** until it has been built and tested there.

## Development setup

Prerequisites and build steps are in the [README](README.md#development). In short:

```bash
cd apps/desktop && flutter pub get && flutter run -d linux
```

Before you push, run the gates:

```bash
scripts/check.sh                 # format, clippy, Rust and Flutter tests, codegen and license notices
scripts/check.sh --integration   # + end-to-end tests (needs xvfb on Linux)
```

Permission tests are skipped when run as root; CI runs them as a normal user.

## Workflow and style

Inspect → plan → implement the smallest coherent change → `scripts/check.sh` → review your
diff → update docs and status markers → describe what passed, what failed and what remains.

- Rust: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`. `unsafe` is denied
  workspace-wide (the generated bridge crate is the only exception).
- Dart: `dart format`, `flutter analyze`.

## Pull requests

1. Open an issue first for anything larger than a small fix, so the approach can be agreed.
2. Keep each pull request focused on one change. Include tests: new detectors need fake-home
   fixtures, and anything near cleanup needs tests for the refusal paths, not only success.
3. Fill in the pull request template, including the safety checklist.
4. Architectural decisions go in a new ADR in `docs/decisions/`.
5. Schema changes add a new numbered file in `crates/prohori_database/migrations/` and append
   it to `MIGRATIONS`. Never edit a released migration.
6. UI follows [ADR-0016](docs/decisions/0016-apple-hig-design-language.md): theme tokens, shared
   widgets, `CupertinoIcons`, WCAG AA contrast in light and dark.
7. Changing the bridge API (`crates/prohori_bridge/src/api`) requires running
   `flutter_rust_bridge_codegen generate` (2.13.0) in `apps/desktop` and committing the
   generated files; CI fails if they drift.

## Dependencies

Explain every new dependency in the pull request: its purpose, maintenance status, license,
and why the standard library or an existing dependency is not enough. Pin versions you have
verified. New dependencies must use a permissive license
compatible with Apache-2.0 (for example MIT, BSD, Apache-2.0, Zlib, ISC). Copyleft licenses
are not accepted. After changing `Cargo.lock`, run `python3 scripts/third_party_licenses.py`
to regenerate the bundled license notices; `scripts/check.sh --deps` checks for known
vulnerabilities.

## License

Prohori is licensed under the [Apache License 2.0](LICENSE). Unless you state otherwise, any
contribution you submit for inclusion is licensed under the same terms, without additional
terms or conditions (Apache-2.0, section 5).
