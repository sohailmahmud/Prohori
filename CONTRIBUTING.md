# Contributing to Prohori

## Ground rules

1. **Safety over reclaimed bytes.** No change may make it possible for a protected or
   unknown resource to be removed, or for a mutation to happen without explicit, revalidated
   user approval. See [`docs/security/CLEANUP_SAFETY.md`](docs/security/CLEANUP_SAFETY.md).
2. **Read-only means read-only.** `prohori_scanner` has a test that fails the build if
   mutating filesystem APIs appear in its source. Do not weaken it.
3. **No network, telemetry or accounts.** Do not add dependencies that phone home.
4. **No fabricated data.** The UI shows measured values or an explicit "not available" state.
5. **Never test against real user data.** Use temporary directories and synthetic fixtures.

## Workflow

Inspect → plan → implement the smallest coherent change → `scripts/check.sh` → review your
diff → update docs and status markers → describe what passed, failed and remains.

- Rust: `cargo fmt`, `cargo clippy -- -D warnings`. `unsafe` is denied workspace-wide
  (the generated bridge crate is the only exception).
- Dart: `dart format`, `flutter analyze`.
- Bridge API changes: edit `crates/prohori_bridge/src/api`, run
  `flutter_rust_bridge_codegen generate` in `apps/desktop`, commit the generated files.
- Schema changes: add a new numbered file in `crates/prohori_database/migrations/` and
  append it to `MIGRATIONS`. Never edit a released migration.
- Significant decisions: add an ADR in `docs/decisions/`.

## Dependencies

Explain every new dependency in the PR: purpose, maintenance status, licence, and why the
standard library or an existing dependency is not enough. Pin versions you have verified.
