#!/bin/sh
# Builds the pinned version of arm (scripts/arm-version.txt) from
# https://github.com/nirwin81/arm into ./bundle/bin, where arm-gui finds it
# during development and where the packaging steps pick it up.
#
# Usage: scripts/fetch-arm.sh [extra cargo install args, e.g. --target X]
set -eu
cd "$(dirname "$0")/.."
tag=$(tr -d ' \r\n' < scripts/arm-version.txt)
echo "Building arm $tag ..."
cargo install --locked --force \
    --git https://github.com/nirwin81/arm --tag "$tag" \
    --root bundle "$@" arm
# arm is GPL-3.0-or-later: ship its licence and where to get the source.
curl -fsSL "https://raw.githubusercontent.com/nirwin81/arm/$tag/LICENSE" -o bundle/ARM-LICENSE.txt
printf 'arm %s\nSource code: https://github.com/nirwin81/arm/tree/%s\n' "$tag" "$tag" > bundle/ARM-SOURCE.txt
bundle/bin/arm -V
