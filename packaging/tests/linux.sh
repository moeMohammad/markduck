#!/usr/bin/env bash
# Installs, runs and removes one Linux package in a clean container.
#
#   packaging/tests/linux.sh fedora:45 packaging/out/MarkDuck_0.1.0_x86_64.rpm
#
# Screenshots and timings end up in packaging/out/tests/<image>.
set -euo pipefail
cd "$(dirname "$0")/../.."

case "$1" in
  fedora:*)     image=registry.fedoraproject.org/$1 ;;
  tumbleweed)   image=registry.opensuse.org/opensuse/tumbleweed:latest ;;
  arch)         image=docker.io/library/archlinux:latest ;;
  debian:*|ubuntu:*) image=docker.io/library/$1 ;;
  *) echo "unknown system $1" >&2; exit 2 ;;
esac
package=$(realpath "$2")
# Downloading it as an artifact drops the permission, as a browser would.
chmod +x "$package"
out=packaging/out/tests/${1/:/-}-${package##*.}
mkdir -p "$out"

engine=${CONTAINER_ENGINE:-$(command -v podman || command -v docker)}
# label=disable: SELinux would otherwise refuse the mounts on a Fedora host.
# shm-size: WebKit passes frames through /dev/shm, and the default 64 MB is tight.
"$engine" run --rm --security-opt label=disable --shm-size=512m \
  -v "$package:/pkg/$(basename "$package"):ro" \
  -v "$PWD/packaging/tests:/tests:ro" \
  -v "$PWD/$out:/out" \
  "$image" bash /tests/linux-container.sh "/pkg/$(basename "$package")" "${VERSION:-$(node packaging/set-version.mjs --print)}"
