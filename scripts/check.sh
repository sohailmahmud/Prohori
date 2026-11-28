#!/usr/bin/env bash
# Local quality gates. Mirrors .github/workflows/ci.yml.
# Usage: scripts/check.sh [--integration]
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== Rust: format";  cargo fmt --all -- --check
echo "== Rust: clippy";  cargo clippy --workspace --all-targets -- -D warnings
echo "== Rust: tests";   cargo test --workspace

cd apps/desktop
echo "== Flutter: codegen up to date"
flutter_rust_bridge_codegen generate
git diff --exit-code -- lib/src/rust ../../crates/prohori_bridge/src/frb_generated.rs
echo "== Flutter: format";  dart format --output=none --set-exit-if-changed lib test integration_test
echo "== Flutter: analyze"; flutter analyze
echo "== Flutter: tests";   flutter test

if [[ "${1:-}" == "--integration" ]]; then
  echo "== Integration (real engine, synthetic fixtures)"
  if [[ "$(uname)" == "Linux" && -z "${DISPLAY:-}" ]]; then
    xvfb-run -a flutter test integration_test -d linux
  else
    flutter test integration_test -d "$(uname | tr '[:upper:]' '[:lower:]' | sed 's/darwin/macos/')"
  fi
fi
echo "All checks passed."
