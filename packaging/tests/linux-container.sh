#!/usr/bin/env bash
# The part of linux.sh that runs inside the container, as root.
set -euo pipefail
package=$1
version=$2

step() { echo "== $*"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
quiet() { "$@" >/tmp/log 2>&1 || { cat /tmp/log; fail "$*"; }; }

# Only what every desktop system has in place before an app is installed.
# It goes in first, so that installing the app has to trigger it by itself.
base_dnf="desktop-file-utils shared-mime-info gtk-update-icon-cache"
base_apt="desktop-file-utils shared-mime-info"
tools_dnf="xorg-x11-server-Xvfb xdotool ImageMagick appstream dbus-daemon dejavu-sans-fonts procps-ng"
tools_zypper="xorg-x11-server-Xvfb xdotool ImageMagick AppStream dbus-1-daemon dejavu-fonts procps"
tools_apt="xvfb xdotool imagemagick appstream dbus dbus-x11 fonts-dejavu-core procps libglib2.0-bin"
tools_pacman="xorg-server-xvfb xdotool imagemagick appstream dbus ttf-dejavu procps-ng desktop-file-utils"

app=markduck
step "install"
case "$package" in
  *.rpm)
    if command -v zypper >/dev/null; then
      quiet zypper -n --no-gpg-checks refresh
      quiet zypper -n install $base_apt findutils
      quiet zypper -n --no-gpg-checks install --no-recommends --allow-unsigned-rpm "$package"
      remove() { quiet zypper -n remove markduck; }
      tools() { quiet zypper -n install --no-recommends $tools_zypper; }
    else
      quiet dnf -y install $base_dnf
      quiet dnf -y install --setopt=install_weak_deps=False "$package"
      remove() { quiet dnf -y remove --no-autoremove markduck; }
      tools() { quiet dnf -y install --setopt=install_weak_deps=False $tools_dnf; }
    fi
    rpm -V markduck || fail "rpm -V"
    ;;
  *.deb)
    export DEBIAN_FRONTEND=noninteractive
    quiet apt-get -q update
    quiet apt-get -qy install --no-install-recommends $base_apt
    quiet apt-get -qy install --no-install-recommends "$package"
    remove() { quiet apt-get -qy purge markduck; }
    tools() { quiet apt-get -qy install --no-install-recommends $tools_apt; }
    ;;
  *.AppImage)
    # Containers have no FUSE.
    export APPIMAGE_EXTRACT_AND_RUN=1
    app=$package
    remove() { :; }
    # An AppImage leaves the graphics driver, fonts and X libraries to the system.
    if command -v pacman >/dev/null; then
      tools() { quiet pacman -Syu --noconfirm $tools_pacman mesa libglvnd; }
    else
      tools() { quiet dnf -y install --setopt=install_weak_deps=False $tools_dnf mesa-libGL mesa-libEGL mesa-libgbm mesa-dri-drivers; }
    fi
    # Its libraries come with it or from the system, and --version needs them all.
    tools
    ;;
esac

step "version"
[ "$("$app" --version)" = "markduck $version" ] || fail "--version says '$("$app" --version 2>&1)'"
if [[ $package != *.AppImage ]]; then
  ldd /usr/bin/markduck | grep "not found" && fail "missing libraries"
  tools

  step "desktop integration"
  desktop-file-validate /usr/share/applications/markduck.desktop
  # --no-net: the URLs are checked by a person, not by every build.
  appstreamcli validate --no-net /usr/share/metainfo/*markduck*.xml
  gio mime text/markdown | grep -q markduck.desktop || fail "not registered for text/markdown"
  touch /tmp/a.mdown
  gio info -a standard::content-type /tmp/a.mdown | grep -q text/markdown || fail ".mdown is not Markdown"
  # Registering is fine, choosing itself as the default is not.
  grep -rl markduck /usr/share/applications/*.list /etc/xdg/mimeapps.list 2>/dev/null |
    grep -v mimeinfo.cache && fail "sets itself as a default"
fi

step "run"
export HOME=/tmp/home XDG_RUNTIME_DIR=/tmp/run APP=$app
mkdir -p "$HOME" && mkdir -p -m 700 "$XDG_RUNTIME_DIR"
cp -r /tests /tmp/docs
Xvfb :7 -screen 0 1100x1100x24 >/tmp/xvfb.log 2>&1 &
export DISPLAY=:7
for _ in $(seq 50); do xdotool getdisplaygeometry >/dev/null 2>&1 && break; sleep .1; done
dbus-run-session -- bash /tests/linux-run.sh

step "remove"
remove
if [[ $package != *.AppImage ]]; then
  gio mime text/markdown | grep markduck && fail "still registered after removal"
fi
# Package manager logs may remember the name.
left=$(find / -xdev \( -path /proc -o -path /sys -o -path /tmp -o -path /pkg -o -path /tests -o -path /out \
  -o -path /var/log -o -path /var/cache \) -prune -o -iname '*markduck*' -print)
[ -z "$left" ] || fail "left behind: $left"
echo "OK"
