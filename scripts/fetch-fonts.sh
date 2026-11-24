#!/usr/bin/env bash
# Puts the launcher's embedded font files in brand/fonts/noto-sans.
# Each file is pinned to one commit of its source repository and checked
# against its SHA-256 before it is kept. A file already there with the right
# checksum is left alone, so the script is safe to run again.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
dest="$root/brand/fonts/noto-sans"

fonts_commit="28b15b4b43b7bed62b5cf6e6b0b5ff5846270535"
fonts_base="https://raw.githubusercontent.com/notofonts/notofonts.github.io/$fonts_commit/fonts/NotoSans/hinted/ttf"

licence_commit="c92b209a838649c205a1565b5f28c1973e049659"
licence_base="https://raw.githubusercontent.com/google/fonts/$licence_commit/ofl/notosans"

files=(
  "NotoSans-Regular.ttf|$fonts_base|478c558ea716033cd60c03438f628dfa75694dcf6b5f6d505a2f05fd2b4f3823"
  "NotoSans-Medium.ttf|$fonts_base|635d93d1131d791f2576de90b3bb0f7cdf61929906e8420a61b5f7f8e76420bb"
  "OFL.txt|$licence_base|cee9892f9f0cc8fe882c9e9537ee6a89621d86ee7ceaf70b02e2b2b1c25c061a"
)

checksum() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

mkdir -p "$dest"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

for entry in "${files[@]}"; do
  IFS='|' read -r name base expected <<<"$entry"
  target="$dest/$name"

  if [[ -f "$target" && "$(checksum "$target")" == "$expected" ]]; then
    echo "ok       $name"
    continue
  fi

  curl --fail --silent --show-error --location --output "$work/$name" "$base/$name"
  actual="$(checksum "$work/$name")"
  if [[ "$actual" != "$expected" ]]; then
    echo "refused  $name: its checksum is $actual, and $expected was expected" >&2
    exit 1
  fi

  mv "$work/$name" "$target"
  echo "fetched  $name"
done

echo "The font files are in $dest"
