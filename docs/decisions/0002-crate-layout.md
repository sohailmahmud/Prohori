# ADR-0002: Introduce crates only when implemented

**Status:** Accepted · 2026-11-28

## Context
The brief lists twelve crates (core, filesystem, discovery, scanner, analyzer, classifier,
cleanup, quarantine, rules, database, platform, ffi_bridge). It also says not to create empty
structure.

## Decision
Milestone 01 has six crates: `prohori_core`, `prohori_filesystem`, `prohori_analyzer`,
`prohori_scanner`, `prohori_database`, `prohori_bridge` (the brief's `ffi_bridge`). All
are prefixed `prohori_` to avoid generic names.

Platform adapters live in `prohori_filesystem::platform` (unix / windows / other). A separate
`platform` crate will be split out when discovery needs OS-specific known-folder resolution,
so that detectors can depend on it without depending on filesystem traversal.

`discovery`, `classifier`, `rules`, `cleanup` and `quarantine` are added in the phases that
implement them.

## Consequences
Fewer crates to maintain now. The read-only property is easy to audit: no crate in the
workspace contains mutation code.
