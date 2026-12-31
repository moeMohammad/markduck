#!/usr/bin/env bash
# Installs the .dmg the way a user does, opens documents with it and quits.
#
#   packaging/tests/macos.sh packaging/out/MarkDuck_0.1.0_universal.dmg
set -euo pipefail
cd "$(dirname "$0")/../.."
dmg=$1
version=$(node packaging/set-version.mjs --print)
out=$PWD/packaging/out/tests/macos
app=/Applications/MarkDuck.app
bin=$app/Contents/MacOS/markduck
mkdir -p "$out"

step() { echo "== $*"; }
fail() {
  echo "FAIL: $*" >&2
  screencapture -x "$out/failure.png" || true
  cat "$timing" "$work/stderr" 2>/dev/null || true
  # The crash report is written a moment after the crash.
  sleep 5
  for report in "$HOME"/Library/Logs/DiagnosticReports/markduck*; do
    [ -e "$report" ] && cp "$report" "$out/"
  done
  exit 1
}
until_ok() { # seconds, command...
  local tries=$(($1 * 5)); shift
  for _ in $(seq "$tries"); do "$@" >/dev/null 2>&1 && return; sleep .2; done
  return 1
}

# Each document has a square of its own colour. The title would be right even for a
# file that could not be opened. The tolerance is for the display's colour profile.
shows() { # name, red, green, blue
  screencapture -x "$out/$1.png" || return 1
  sips -s format bmp "$out/$1.png" --out "$work/$1.bmp" >/dev/null || return 1
  python3 - "$work/$1.bmp" "$2" "$3" "$4" <<'PY'
import struct, sys
data = open(sys.argv[1], "rb").read()
red, green, blue = map(int, sys.argv[2:])
start = struct.unpack_from("<I", data, 10)[0]
step = struct.unpack_from("<H", data, 28)[0] // 8
hits = sum(
    abs(data[i] - blue) < 40 and abs(data[i + 1] - green) < 40 and abs(data[i + 2] - red) < 40
    for i in range(start, len(data) - step, step)
)
print(f"{hits} pixels of the square")
sys.exit(hits < 2000)
PY
}

work=$(mktemp -d)
timing=$work/timing
cp -R packaging/tests "$work/docs"

step "install"
hdiutil attach -nobrowse -readonly -mountpoint "$work/dmg" "$dmg" >/dev/null
[ -L "$work/dmg/Applications" ] || fail "no Applications folder to drag onto"
cp -R "$work/dmg/MarkDuck.app" /Applications/
hdiutil detach "$work/dmg" >/dev/null

step "signature and architectures"
codesign --verify --deep --strict --verbose=2 "$app"
codesign -dv "$app" 2>&1 | grep "Signature=adhoc" || fail "not signed ad hoc"
[ "$(lipo -archs "$bin" | tr ' ' '\n' | sort | xargs)" = "arm64 x86_64" ] || fail "archs: $(lipo -archs "$bin")"
[ "$("$bin" --version)" = "markduck $version" ] || fail "--version"
if arch -x86_64 /usr/bin/true 2>/dev/null; then
  [ "$(arch -x86_64 "$bin" --version)" = "markduck $version" ] || fail "--version on Intel"
else
  echo "no Rosetta here, the Intel half was not run"
fi

step "file type"
lsregister=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
# A copy with cp does not go through Finder, which would register it.
"$lsregister" -f "$app"
# Compiled first: running Swift registers Xcode again.
swiftc -o "$work/handlers" packaging/tests/macos-handlers.swift
if [ -n "${CI:-}" ]; then
  # Xcode is the default for Markdown wherever it is installed, which would hide
  # whether MarkDuck leaves TextEdit in place on an ordinary Mac.
  for xcode in /Applications/Xcode*.app; do "$lsregister" -u "$xcode" 2>/dev/null || true; done
fi
sleep 1
"$work/handlers" "$work/docs" | tee "$out/handlers.txt"
grep -q "FAIL" "$out/handlers.txt" && fail "file type registration"

step "open"
open -a MarkDuck --stderr "$work/stderr" --env "MARKDUCK_TIMING=$timing" "$work/docs/sample.md"
until_ok 30 grep -q shown "$timing" || fail "never shown"
tee "$out/timing.txt" < "$timing"
sleep 3 # math and diagram arrive after the window
shows window 242 183 5 || fail "sample.md is not on the screen"
title() { osascript -e 'tell application "System Events" to get name of windows of process "markduck"'; }
title | grep sample.md || fail "window title: $(title 2>&1)"

step "open another"
open -a MarkDuck "$work/docs/second.md"
second() { title | grep second.md; }
until_ok 10 second || fail "the second file did not reach the window: $(title 2>&1)"
[ "$(pgrep -x markduck | wc -l | xargs)" = 1 ] || fail "more than one process"
sleep 1
shows second 47 111 237 || fail "second.md is not on the screen"

step "quit"
osascript -e 'quit app "MarkDuck"'
gone() { ! pgrep -x markduck; }
until_ok 10 gone || fail "still running after quit"
rm -rf "$app"
echo "OK"
