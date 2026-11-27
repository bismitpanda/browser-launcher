#!/usr/bin/env bash
# Puts the Windows icon file, brand/icons/browser-launcher.ico, together from the
# rendered PNGs beside it, each stored whole as one image. Run it when the icon
# changes, after rendering the PNGs again. An icon entry stores its side in one
# byte, where 0 means 256, so no size above 256 goes in.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
icons="$root/brand/icons"
target="$icons/browser-launcher.ico"
sizes=(16 24 32 48 64 128 256)

byte() { printf "\\x$(printf %02x "$1")"; }
le16() { byte $(($1 & 255)); byte $(($1 >> 8 & 255)); }
le32() { le16 $(($1 & 65535)); le16 $(($1 >> 16 & 65535)); }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

{
  le16 0
  le16 1
  le16 "${#sizes[@]}"
  offset=$((6 + 16 * ${#sizes[@]}))
  for size in "${sizes[@]}"; do
    length=$(wc -c <"$icons/$size.png")
    byte $((size % 256))
    byte $((size % 256))
    byte 0
    byte 0
    le16 1
    le16 32
    le32 "$length"
    le32 "$offset"
    offset=$((offset + length))
  done
  for size in "${sizes[@]}"; do
    cat "$icons/$size.png"
  done
} >"$work/icon.ico"

mv "$work/icon.ico" "$target"
echo "The Windows icon file is $target"
