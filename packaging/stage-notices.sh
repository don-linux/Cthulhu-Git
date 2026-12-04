#!/usr/bin/env bash
# Copies the app's MIT license and the notices of the fonts and icons compiled
# into the binary into DIR: DIR/LICENSE, DIR/fonts/<face>/*.txt,
# DIR/fonts/FONTS.md and DIR/icons/LICENSE. Each license requires its notice
# to travel with the work. Every package build runs it from the repository
# root: bash packaging/stage-notices.sh DIR
set -euo pipefail
dest="$1"
mkdir -p "$dest/fonts" "$dest/icons"
while IFS= read -r -d '' licence; do
  face="$(dirname "${licence#assets/fonts/}")"
  mkdir -p "$dest/fonts/$face"
  cp "$licence" "$dest/fonts/$face/"
done < <(find assets/fonts -type f -name '*.txt' -print0)
cp LICENSE "$dest/"
cp docs/FONTS.md "$dest/fonts/"
cp assets/icons/LICENSE "$dest/icons/"
