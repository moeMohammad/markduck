#!/usr/bin/env bash
# Runs update.mjs on Linux, with its own X server and session bus.
#
#   packaging/tests/update.sh binary|appimage|rpm|deb
set -euo pipefail
cd "$(dirname "$0")/../.."
if [ -z "${MARKDUCK_INNER:-}" ]; then
  # Its own home as well, so that no settings of yours are touched.
  home=$(mktemp -d)
  trap 'rm -rf "$home"' EXIT
  mkdir -m 700 "$home/run"
  env -u WAYLAND_DISPLAY -u XDG_DATA_HOME -u XDG_CONFIG_HOME -u XDG_CACHE_HOME \
    MARKDUCK_INNER=1 HOME="$home" XDG_RUNTIME_DIR="$home/run" GDK_BACKEND=x11 \
    dbus-run-session -- "$0" "$@"
  exit
fi
Xvfb :97 -screen 0 1100x1000x24 >/dev/null 2>&1 &
display=$!
trap 'kill $display' EXIT
export DISPLAY=:97
for _ in $(seq 50); do xdotool getdisplaygeometry >/dev/null 2>&1 && break; sleep .1; done
openbox >/dev/null 2>&1 &
node packaging/tests/update.mjs run "$1"
