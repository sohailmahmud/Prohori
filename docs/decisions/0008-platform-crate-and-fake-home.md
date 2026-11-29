# ADR-0008: Platform crate, and testing detection against a fake home

**Status:** Accepted · 2026-11-29

## Decision
- `prohori_platform` resolves the home folder plus the config, data and cache folders from an
  injectable `Environment` (target OS plus variables). Resolution is pure, so macOS and Windows
  path logic is unit-tested on Linux. Relative or empty variables are ignored. A missing home
  means "unknown", never a guess. This is the split ADR-0002 anticipated.
- Production detection uses `Environment::current()`. All Rust detector and engine tests use
  synthetic fake homes in temporary directories.
- The end-to-end detection test (`integration_test/discovery_flow_test.dart`) runs the real app
  with `HOME` set to a disposable `prohori-fake-home.*` temporary directory. **It refuses to run
  otherwise**, so it can never inspect a developer's real AI tool data. `scripts/check.sh
  --integration` sets this up and pins the toolchain locations (`CARGO_HOME`, `RUSTUP_HOME`,
  `PUB_CACHE`, `GIT_CONFIG_GLOBAL`) to the real home.

## Consequences
The end-to-end detection test currently runs on Linux only. On Windows, `USERPROFILE` and
`APPDATA` would need the same treatment.
