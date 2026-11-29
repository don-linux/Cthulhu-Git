#!/usr/bin/env bash
# Copies the notices of the fonts and icons compiled into the binary into DIR:
# DIR/fonts/<face>/*.txt, DIR/fonts/FONTS.md and DIR/icons/LICENSE. The
# licenses require the notice to travel with the font. Every package build
# runs it from the repository root: bash packaging/stage-notices.sh DIR
set -euo pipefail
dest="$1"
mkdir -p "$dest/fonts" "$dest/icons"
while IFS= read -r -d '' licence; do
  face="$(dirname "${licence#assets/fonts/}")"
  mkdir -p "$dest/fonts/$face"
  cp "$licence" "$dest/fonts/$face/"
done < <(find assets/fonts -type f -name '*.txt' -print0)
cp docs/FONTS.md "$dest/fonts/"
cp assets/icons/LICENSE "$dest/icons/"
