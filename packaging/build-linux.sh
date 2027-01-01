#!/usr/bin/env bash
# Builds the Linux packages into packaging/out, named as they are published.
#
#   packaging/build-linux.sh               everything, release profile
#   packaging/build-linux.sh deb rpm       only these
#   BINARY=target/fast/markduck packaging/build-linux.sh deb rpm
#                                          wrap an existing binary, no build
#
# For packaging/tests/update.mjs: OUT, another folder; CONFIG, a file with changes
# to tauri.conf.json; VERSION, the version named there; PROFILE, which cannot be
# changed for the AppImage, as Tauri only bundles from release.
set -euo pipefail
cd "$(dirname "$0")/.."

formats=("$@")
[ ${#formats[@]} -gt 0 ] || formats=(deb rpm binary appimage)
wants() { [[ " ${formats[*]} " == *" $1 "* ]]; }

VERSION=${VERSION:-$(node packaging/set-version.mjs --print)}
profile=${PROFILE:-release}
target=${CARGO_TARGET_DIR:-target}
out=${OUT:-packaging/out}
config=(${CONFIG:+--config "$CONFIG"})
mkdir -p "$out"

if [ -z "${BINARY:-}" ]; then
  # Built once here and wrapped several times below. All but the AppImage have to
  # take it before the AppImage step, which rewrites a marker inside the binary.
  npx tauri build --no-bundle "${config[@]}" -- --profile "$profile"
  BINARY=$target/$profile/markduck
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
if wants binary; then
  # What copies under ~/.local update themselves with.
  tar --create --gzip --owner=0 --group=0 --numeric-owner --mode=u+rw,go+r \
    --file "$out/MarkDuck_${VERSION}_x86_64.tar.gz" \
    --directory "$(dirname "$BINARY")" "$(basename "$BINARY")" \
    --directory "$PWD" LICENSE THIRD-PARTY-NOTICES.txt
fi
if wants appimage; then
  npx tauri bundle --bundles appimage "${config[@]}"
  # Tauri names it after Debian's architecture; everyone else says x86_64.
  mv "$target/release/bundle/appimage/MarkDuck_${VERSION}_amd64.AppImage" \
    "$out/MarkDuck_${VERSION}_x86_64.AppImage"
fi
ls -l "$out"
