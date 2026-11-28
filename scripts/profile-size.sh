#!/usr/bin/env bash
# usage: scripts/profile-size.sh
# Measures what takes the space in both programs, on the host with cargo-bloat, cargo-llvm-lines
# and cargo-machete, writing into ~/.cache/browser-launcher/profile/runs/<time>-size/.
# It builds into the profiling target folder with the profiling build's settings, so a pass of
# scripts/profile.sh before it leaves nothing to rebuild. See agent-docs/profiling.md.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cache="$HOME/.cache/browser-launcher/profile"
export CARGO_TARGET_DIR="$cache/target"
out="$cache/runs/$(date -u +%Y-%m-%dT%H-%M-%S)-size"
mkdir -p "$out"
cd "$root"

profiling() { CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=line-tables-only "$@"; }

for program in browser-launcher:browser-launcher-app blauncher:browser-launcher-cli; do
  bin="${program%%:*}"
  package="${program##*:}"
  profiling cargo bloat --release --locked -p "$package" --bin "$bin" --crates -n 40 >"$out/bloat-$bin-crates.txt"
  profiling cargo bloat --release --locked -p "$package" --bin "$bin" -n 0 >"$out/bloat-$bin-functions.txt"
  size -A "$CARGO_TARGET_DIR/release/$bin" >"$out/sections-$bin.txt"
done

for package in browser-launcher-core browser-launcher-app browser-launcher-cli; do
  cargo llvm-lines --locked -p "$package" >"$out/llvm-lines-$package.txt" 2>/dev/null
done

cargo tree --locked -d --workspace -e normal --depth 0 >"$out/duplicates.txt"
cargo tree --locked -d --workspace -e normal >"$out/duplicates-paths.txt"
cargo machete >"$out/machete.txt" 2>&1 || true
echo "$out"
