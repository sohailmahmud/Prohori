# Detector SDK: design (not implemented)

**Status: design only.** The brief puts dynamic third-party plugins out of MVP scope. All
detectors today are built-in Rust code. This document records how an SDK could be added
without weakening any safety property. Nothing here exists in the codebase.

## Goals
- Let teams describe the storage of internal tools without changing Prohori's code.
- Keep every current guarantee: no contents read, no links followed, no commands run, no
  mutation, evidence for every classification, monotonic classifier, review-only for
  unverified data.

## Proposed model: declarative manifests, not code
A detector would be a **data file**, never executable code (no WASM, scripts or dynamic
libraries):

```toml
[detector]
id = "acme.buildtool"          # reverse-DNS, unique
name = "Acme Build Tool"
version = "1.0.0"
platforms = ["linux", "macos", "windows"]
process_names = ["acmebuild"]
evidence_reviewed_on = "2026-11-30"

[[root]]
label = "Acme cache"
path = { base = "cache", join = "acme" }   # base ∈ home | config | data | cache
report_unmatched = true

[[root.rule]]
name = { exact = "downloads" }
expect = "dir"
category = "cache"
classification = "review_required"         # see restrictions
risk = "low"
summary = "Downloaded artifacts; re-fetched by `acmebuild fetch`."
source = "https://docs.acme.example/cache"
```

The manifest is interpreted by the existing `RootSpec`/`Rule` engine, so it inherits the
home-folder guard, link handling and type checks.

## Restrictions on third-party manifests
- **No `verified_disposable`.** Third-party evidence is unverified, so at most
  `review_required`. `protected` and `unknown` are always allowed.
- `name = any` only with `protected` (same as built-ins).
- Paths only relative to `home`, `config`, `data` or `cache`, with no `..`, no absolute paths
  and no environment-variable expansion.
- No commands and no network. CLI access stays in `prohori_adapters`, with built-in adapters only.
- Manifests are size-limited, schema-validated, rejected whole on any error, and shown to the
  user (id, roots, rules) before they are enabled.
- A built-in detector's id can't be overridden or shadowed.

## Trust and distribution (open questions)
- Signing: manifests signed by an organization key the user explicitly trusts?
- Update policy: version pinning, and re-confirmation when classifications change.
- Conflicts: two manifests claiming the same path → both resources protected (the same
  overlap rule as ADR-0014).

## Testing kit
A published fake-home fixture builder plus `discover_classified`, so manifest authors can
assert classifications exactly the way `crates/prohori_discovery/tests/ecosystem.rs` does.
