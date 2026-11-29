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
  if [[ "$(uname)" == "Linux" ]]; then device=linux; elif [[ "$(uname)" == "Darwin" ]]; then device=macos; else device=windows; fi
  run() { if [[ "$device" == "linux" && -z "${DISPLAY:-}" ]]; then xvfb-run -a "$@"; else "$@"; fi; }

  echo "== Integration: scan (real engine, synthetic fixtures)"
  run flutter test integration_test/scan_flow_test.dart -d "$device"

  # Detection reads $HOME. Run it against a disposable fake home only; the test
  # refuses to run otherwise. Toolchain locations are pinned to the real home.
  echo "== Integration: detection (fake HOME)"
  real_home="$HOME"
  fake_home="$(mktemp -d -t prohori-fake-home.XXXXXX)"
  trap 'rm -rf "$fake_home"' EXIT
  run env HOME="$fake_home" \
    GIT_CONFIG_GLOBAL="${GIT_CONFIG_GLOBAL:-$real_home/.gitconfig}" \
    PUB_CACHE="${PUB_CACHE:-$real_home/.pub-cache}" \
    CARGO_HOME="${CARGO_HOME:-$real_home/.cargo}" \
    RUSTUP_HOME="${RUSTUP_HOME:-$real_home/.rustup}" \
    XDG_CONFIG_HOME= XDG_DATA_HOME= XDG_CACHE_HOME= CLAUDE_CONFIG_DIR= CODEX_HOME= \
    flutter test integration_test/discovery_flow_test.dart -d "$device"
fi
echo "All checks passed."
