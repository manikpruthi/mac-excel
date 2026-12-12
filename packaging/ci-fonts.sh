#!/usr/bin/env bash
# Fetch the reviewed font input used by the extended glyph-coverage tests.
set -euo pipefail

destination="${1:?Supply a directory for the pinned fonts}"
revision=b076417b5880bd4154bd22f00695b1d28c6bea83
sha256=35eadfeb7e4217a933f24b73a3d190b90fed81e6c933266f092c161746c0a9eb
archive="$(mktemp)"
trap 'rm -f "$archive"' EXIT

curl --fail --silent --show-error --location --retry 3 \
    "https://codeload.github.com/storytold/craft-fonts/tar.gz/$revision" -o "$archive"
printf '%s  %s\n' "$sha256" "$archive" | shasum -a 256 -c -
mkdir -p "$destination"
tar -xzf "$archive" --strip-components=1 -C "$destination"
