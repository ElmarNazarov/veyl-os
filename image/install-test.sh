#!/usr/bin/env bash
# Install output/veyl.iso on a virtual USB disk, encrypted, and start it:
#   image/install-test.sh [shared|by-hand]
# A second disk looks like a Windows disk and must stay the same, byte for byte.
# "shared" installs into free space of the disk that has Windows instead.
# Pictures: output/install/*.png. Look at them afterwards.
# A kickstart file answers the questions here. The windows of the installer need a look
# by hand: "image/install-test.sh by-hand", then commands of image/test/install.py.
set -euo pipefail

# The variant as the first word is from the time of two images.
case "${1:-}" in standard | nvidia) shift ;; esac
mode="${1:-automatic}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi
out="${VEYL_OUTPUT:-$root/output}"
[ -e "$out/veyl.iso" ] || { echo "first run image/build.sh iso" >&2; exit 66; }

docker build -q -t veyl-install-test:45 - <<'END'
FROM veyl-dev:45
RUN dnf install -y --setopt=install_weak_deps=False dosfstools mtools && dnf clean all
END

docker run --rm --privileged -v /lib/modules:/lib/modules:ro alpine \
  sh -c 'test -e /dev/kvm || modprobe kvm_intel || modprobe kvm_amd; test -e /dev/dri/renderD128 || modprobe vgem'

# Only files in a Docker volume serve as disks. No disk of this computer is passed in.
volume="veyl-install-test"
box=(--init --device /dev/kvm --device /dev/dri -v "$root:/src" -v "$out:/src/output" -v "$volume:/disks")
if [ "$mode" = by-hand ]; then
  echo "In another terminal: docker exec veyl-install-test python3 /src/image/test/install.py shot now"
  exec docker run --rm --name veyl-install-test "${box[@]}" -e "ISO=veyl.iso" \
    veyl-install-test:45 python3 -u /src/image/test/install.py vm
fi
action=check
if [ "$mode" = shared ]; then
  action=shared
  box+=(-e SHARED=1)
fi
docker volume rm -f "$volume" >/dev/null
trap 'docker volume rm -f "$volume" >/dev/null' EXIT
docker run --rm --name veyl-install-test "${box[@]}" veyl-install-test:45 \
  python3 -u /src/image/test/install.py "$action"
