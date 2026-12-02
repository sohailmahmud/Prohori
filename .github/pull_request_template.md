## What and why

<!-- What does this change, and why? Link the issue. -->

## How it was tested

<!-- Commands run and platforms. `scripts/check.sh` (add `--integration` for UI or cleanup changes). -->

## Safety checklist

- [ ] No new filesystem mutation outside `prohori_quarantine`, and no direct deletion.
- [ ] Cleanup still goes through preview → approval → revalidation → journal; nothing runs in the background.
- [ ] Protected and Unknown data is never offered; classifier guards are not weakened.
- [ ] New detector paths or classifications cite an official source in `docs/product/DETECTORS.md`.
- [ ] No network, telemetry or fabricated numbers.
- [ ] Tests use temporary folders or fake homes only.
- [ ] Platform claims match what was built and tested.
- [ ] New dependencies are permissively licensed; `scripts/third_party_licenses.py` was re-run if `Cargo.lock` changed.
- [ ] Docs and ADRs updated where behaviour or decisions changed.
