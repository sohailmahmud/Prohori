# ADR-0003: Bridge DTOs separate from core contracts

**Status:** Accepted · 2026-11-28

## Decision
`prohori_bridge::api` defines its own DTOs (`ScanReportDto`, `ScanEvent`, …) and converts
from `prohori_core` types in `engine.rs`.

- Core types stay free of bridge annotations and mirroring, so detectors and future CLIs can
  use them directly.
- Byte counts cross the bridge as `i64`, which flutter_rust_bridge maps to a Dart `int`.
  `u64` would map to `BigInt`. Values are clamped at `i64::MAX`, about 8 EiB.
- `ScanEvent` is a struct with a `kind` enum and optional payloads, not a data-carrying enum.
  This avoids the `freezed` code-generation dependency in Dart.
- Fallible functions return `anyhow::Result`, surfaced in Dart as exceptions with the message.
- The bridge crate uses **edition 2021**, because the generated `frb_generated.rs` uses
  `#[no_mangle]` without the `unsafe(...)` wrapper that edition 2024 requires. It is also
  the only crate where `unsafe` code (generated) is allowed.
- All orchestration logic (`Engine`) is plain Rust taking an `emit` callback, so it is tested
  without Flutter.

## Consequences
There is some conversion boilerplate. Changing the bridge API requires running
`flutter_rust_bridge_codegen generate` and committing the generated files. `scripts/check.sh`
detects drift.
