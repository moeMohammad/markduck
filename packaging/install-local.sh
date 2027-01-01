#!/usr/bin/env bash
# Builds MarkDuck from this folder and installs it for the current user on Linux.
# Needs no password and asks nothing, so scripts and agents can run it.
#
#   packaging/install-local.sh             build and install under ~/.local
#   packaging/install-local.sh --remove    take it away again, settings stay
#
#   PREFIX=/some/folder                    instead of ~/.local
#   BINARY=target/release/markduck         install this program, no build
set -euo pipefail
cd "$(dirname "$0")/.."

[ "$(uname)" = Linux ] || { echo "On this system, run: npx tauri build" >&2; exit 1; }
[ "$(id -u)" != 0 ] || { echo "Run this as yourself, not as root." >&2; exit 1; }

prefix=${PREFIX:-$HOME/.local}
share=$prefix/share
program=$prefix/bin/markduck
desktop=$share/applications/markduck.desktop
mime=$share/mime/packages/markduck.xml
icons=(
  "icons/32x32.png 32x32/apps/markduck.png"
  "icons/128x128.png 128x128/apps/markduck.png"
  "icons/128x128@2x.png 256x256/apps/markduck.png"
  "icons/icon.png 512x512/apps/markduck.png"
  "icons/icon.svg scalable/apps/markduck.svg"
)

# Only caches of what can open what. Neither tool sets a default.
refresh() {
  if command -v update-mime-database >/dev/null; then update-mime-database "$share/mime"; fi
  if command -v update-desktop-database >/dev/null; then update-desktop-database -q "$share/applications"; fi
}

if [ "${1:-}" = --remove ]; then
  rm -f "$program" "$desktop" "$mime" "$share/markduck/package"
  for icon in "${icons[@]}"; do rm -f "$share/icons/hicolor/${icon#* }"; done
  rmdir "$share/markduck" 2>/dev/null || true
  [ ! -d "$share/mime/packages" ] || refresh
  echo "removed $program"
  exit
elif [ $# -gt 0 ]; then
  echo "unknown option $1" >&2
  exit 2
fi

binary=${BINARY:-}
if [ -z "$binary" ]; then
  [ -d node_modules ] || npm ci
  # The page first: cargo packs dist/ into the program.
  npm run build
  cargo build -p markduck --profile fast --features custom-protocol --locked
  binary=${CARGO_TARGET_DIR:-target}/fast/markduck
fi

mkdir -p "$share/applications" "$share/mime/packages" "$share/markduck" "$prefix/bin"
# Renamed into place: a MarkDuck that is running keeps its old file.
install -m 755 "$binary" "$program.installing"
mv -f "$program.installing" "$program"
# The full path, because the desktop may not have ~/.local/bin on its PATH.
sed "s|^Exec=markduck|Exec=\"$program\"|" src-tauri/linux/markduck.desktop > "$desktop"
install -m 644 src-tauri/linux/markduck-mime.xml "$mime"
for icon in "${icons[@]}"; do
  install -D -m 644 "src-tauri/${icon% *}" "$share/icons/hicolor/${icon#* }"
done
# With this the app knows that it may replace itself with the next release.
install -m 644 src-tauri/linux/package/binary "$share/markduck/package"
refresh

echo "installed $("$program" --version) as $program"
if pgrep -u "$(id -u)" -x markduck >/dev/null; then
  echo "MarkDuck is running. Close its window to get the new version at the next start."
fi
