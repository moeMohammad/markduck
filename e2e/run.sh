#!/usr/bin/env bash
# Tests of the real app, driven through WebKitGTK's WebDriver, on a screen and
# session bus of its own. Needs WebKitWebDriver, Xvfb, openbox, dbus, node.
#
#   e2e/run.sh                 all of them, against target/fast/markduck
#   e2e/run.sh -t 'reload'     only those whose name matches
#
# On Fedora without the packages installed, in the project's test container:
#   podman run --rm --security-opt label=disable --shm-size=512m -v "$PWD:/w" -w /w markduck-test e2e/run.sh
set -euo pipefail
cd "$(dirname "$0")/.."

args=()
[ "${1:-}" = -t ] && args=(--test-name-pattern "$2")
export MARKDUCK_BIN=${MARKDUCK_BIN:-$PWD/target/fast/markduck}
[ -x "$MARKDUCK_BIN" ] || { echo "no binary at $MARKDUCK_BIN" >&2; exit 2; }

work=$(mktemp -d)
trap 'kill $(jobs -p) 2>/dev/null; rm -rf "$work"' EXIT
Xvfb -displayfd 3 -screen 0 1100x1100x24 3>"$work/display" >/dev/null 2>&1 &
for _ in $(seq 100); do [ -s "$work/display" ] && break; sleep .05; done
export DISPLAY=:$(cat "$work/display")
# The app is an X11 client here, even when run from a Wayland session.
unset WAYLAND_DISPLAY
export GDK_BACKEND=x11 E2E_WORK=$work
mkdir -m 700 "$work/run"
export XDG_RUNTIME_DIR=$work/run
openbox >/dev/null 2>&1 &

dbus-run-session -- node --test --test-concurrency=1 --test-reporter=spec "${args[@]}" e2e/*.test.mjs
