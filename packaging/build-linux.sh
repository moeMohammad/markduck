#!/usr/bin/env bash
# Builds the three Linux packages into packaging/out, named as they are published.
#
#   packaging/build-linux.sh               everything, release profile
#   packaging/build-linux.sh deb rpm       only these
#   BINARY=target/fast/markduck packaging/build-linux.sh deb rpm
#                                          wrap an existing binary, no build
set -euo pipefail
cd "$(dirname "$0")/.."

formats=("$@")
[ ${#formats[@]} -gt 0 ] || formats=(deb rpm appimage)
wants() { [[ " ${formats[*]} " == *" $1 "* ]]; }

VERSION=$(node packaging/set-version.mjs --print)
target=${CARGO_TARGET_DIR:-target}
out=packaging/out
mkdir -p "$out"

if [ -z "${BINARY:-}" ]; then
  # Built once here and wrapped three times below. For the .deb and .rpm it has to
  # be taken before the AppImage step, which rewrites a marker inside the binary.
  npx tauri build --no-bundle
  BINARY=$target/release/markduck
fi
export VERSION BINARY

nfpm=${NFPM:-nfpm}
if wants deb; then
  "$nfpm" package --config packaging/nfpm.yaml --packager deb \
    --target "$out/MarkDuck_${VERSION}_amd64.deb"
fi
if wants rpm; then
  "$nfpm" package --config packaging/nfpm.yaml --packager rpm \
    --target "$out/MarkDuck_${VERSION}_x86_64.rpm"
fi
if wants appimage; then
  npx tauri bundle --bundles appimage
  # Tauri names it after Debian's architecture; everyone else says x86_64.
  mv "$target/release/bundle/appimage/MarkDuck_${VERSION}_amd64.AppImage" \
    "$out/MarkDuck_${VERSION}_x86_64.AppImage"
fi
ls -l "$out"
