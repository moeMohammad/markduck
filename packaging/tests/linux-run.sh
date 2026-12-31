#!/usr/bin/env bash
# Runs $APP under the X server and session bus that linux-container.sh set up.
set -euo pipefail
fail() {
  echo "FAIL: $*" >&2
  tail -n 40 /tmp/app.log /tmp/second.log 2>/dev/null >&2 || true
  import -window root /out/failure.png || true
  exit 1
}
until_ok() { # seconds, command...
  local tries=$(($1 * 10)); shift
  for _ in $(seq "$tries"); do "$@" >/dev/null 2>&1 && return; sleep .1; done
  return 1
}

# Relative on purpose: the AppImage runtime and WebKit both like to change folder.
cd /tmp/docs
export MARKDUCK_TIMING=/tmp/timing
"$APP" sample.md >/tmp/app.log 2>&1 &
app=$!
until_ok 30 grep -q "shown" /tmp/timing || fail "never shown"
cat /tmp/timing | tee /out/timing.txt
until_ok 5 xdotool search --onlyvisible --name sample.md || fail "no window titled sample.md"
sleep 2 # math and diagram arrive after the window
import -window root /out/window.png
# A blank or crashed web view is a handful of flat colours; text is not.
colours=$(identify -format %k /out/window.png)
[ "$colours" -gt 60 ] || fail "the window looks empty ($colours colours)"

timeout 20 "$APP" second.md >/tmp/second.log 2>&1 || fail "the second launch did not hand over and exit"
until_ok 5 xdotool search --onlyvisible --name second.md || fail "the second file did not reach the window"
[ "$(xdotool search --onlyvisible --name '\.md' | wc -l)" = 1 ] || fail "more than one window"
sleep .5
import -window root /out/second.png

kill -0 "$app" || fail "the app went away"
kill "$app"
wait "$app" || true
