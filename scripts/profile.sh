#!/usr/bin/env bash
# usage: scripts/profile.sh [--profiler none|perf|samply|heaptrack] [--sizes "30 600 3000"] [--runs N]
#                           [--scenarios "..."] [--cpus 0-3] [--memory 6g] [--no-build]
# Builds the release programs with their symbols kept, builds the profiling image, and runs one
# pass in a container on made-up browser folders, writing into
# ~/.cache/browser-launcher/profile/runs/<time>-<profiler>/. See agent-docs/profiling.md.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cache="$HOME/.cache/browser-launcher/profile"
target="$cache/target"
image=browser-launcher-profile
samply_version=0.13.1
samply_sha256=61875daad67888798690dea3cb2748279df6ac299c5c6a857d67eed7642473d9

profiler=none
sizes=""
runs=15
scenarios=""
cpus=0-3
memory=6g
build=1
while (($#)); do
  case "$1" in
    --profiler) profiler="$2"; shift 2 ;;
    --sizes) sizes="$2"; shift 2 ;;
    --runs) runs="$2"; shift 2 ;;
    --scenarios) scenarios="$2"; shift 2 ;;
    --cpus) cpus="$2"; shift 2 ;;
    --memory) memory="$2"; shift 2 ;;
    --no-build) build=0; shift ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done

case "$profiler" in
  none) default_sizes="30 600 3000"; default_scenarios="floors starts ruled session idle cli" ;;
  perf | samply) default_sizes="3000"; default_scenarios="start search scroll settings pin idle cli-list" ;;
  heaptrack) default_sizes="3000"; default_scenarios="start" ;;
  *) echo "--profiler is one of none, perf, samply, heaptrack" >&2; exit 2 ;;
esac
sizes="${sizes:-$default_sizes}"
scenarios="${scenarios:-$default_scenarios}"

if ((build)); then
  (cd "$root" && CARGO_TARGET_DIR="$target" CARGO_PROFILE_RELEASE_STRIP=false \
    CARGO_PROFILE_RELEASE_DEBUG=line-tables-only \
    cargo build --release --locked -p browser-launcher-app -p browser-launcher-cli)
fi
for program in browser-launcher blauncher; do
  [[ -x "$target/release/$program" ]] || { echo "$target/release/$program is missing; run without --no-build" >&2; exit 1; }
done

mkdir -p "$cache/image"
cp "$root/scripts/profile/Dockerfile" "$cache/image/Dockerfile"
docker build -q -t "$image" --build-arg "SAMPLY_VERSION=$samply_version" \
  --build-arg "SAMPLY_SHA256=$samply_sha256" "$cache/image" >/dev/null

stamp="$(date -u +%Y-%m-%dT%H-%M-%S)"
run="$cache/runs/$stamp-$profiler"
mkdir -p "$run/out"
{
  echo "commit $(git -C "$root" rev-parse HEAD)$(git -C "$root" diff --quiet HEAD || echo ' with uncommitted changes')"
  echo "profiler $profiler; sizes $sizes; runs $runs; scenarios $scenarios; cpus $cpus; memory $memory"
  echo "image $(docker image inspect -f '{{.Id}}' "$image")"
  stat -c '%s bytes %n' "$target/release/browser-launcher" "$target/release/blauncher"
} >"$run/out/pass.txt"

echo "Profiling into $run"
docker run --rm --init --name "$image-$stamp" \
  --cpuset-cpus "$cpus" --memory "$memory" --memory-swap "$memory" \
  --network none --cap-add PERFMON --cap-add IPC_LOCK \
  --user "$(id -u):$(id -g)" -e HOME=/tmp/home \
  -v "$root:$root:ro" \
  -v "$target/release/browser-launcher:/opt/browser-launcher/browser-launcher:ro" \
  -v "$target/release/blauncher:/opt/browser-launcher/blauncher:ro" \
  -v "$run:$run:rw" \
  "$image" bash "$root/scripts/profile/inside.sh" "$run" "$profiler" "$sizes" "$runs" "$scenarios"
echo "Done: $run/out"
