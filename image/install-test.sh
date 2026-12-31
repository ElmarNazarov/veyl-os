#!/usr/bin/env bash
# Install output/veyl-<variant>.iso on a virtual USB disk, encrypted, and start it:
#   image/install-test.sh [standard|nvidia]
# A second disk looks like a Windows disk and must stay the same, byte for byte.
# "shared" as the second word installs into free space of the disk that has Windows instead.
# Pictures: output/install/*.png. Look at them afterwards.
# A kickstart file answers the questions here. The windows of the installer need a look
# by hand: "image/install-test.sh nvidia by-hand", then commands of image/test/install.py.
set -euo pipefail

variant="${1:-standard}"
mode="${2:-automatic}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi
out="${VEYL_OUTPUT:-$root/output}"
[ -e "$out/veyl-$variant.iso" ] || { echo "first run image/build.sh iso $variant" >&2; exit 66; }

docker build -q -t veyl-install-test:45 - <<'END'
FROM veyl-dev:45
RUN dnf install -y --setopt=install_weak_deps=False dosfstools mtools && dnf clean all
END

docker run --rm --privileged -v /lib/modules:/lib/modules:ro alpine \
  sh -c 'test -e /dev/kvm || modprobe kvm_intel || modprobe kvm_amd; test -e /dev/dri/renderD128 || modprobe vgem'

# Only files in a Docker volume serve as disks. No disk of this computer is passed in.
volume="veyl-install-test"
box=(--init --device /dev/kvm --device /dev/dri -v "$root:/src" -v "$out:/src/output" -v "$volume:/disks" -e "VARIANT=$variant")
if [ "$mode" = by-hand ]; then
  echo "In another terminal: docker exec veyl-install-test python3 /src/image/test/install.py shot now"
  exec docker run --rm --name veyl-install-test "${box[@]}" -e "ISO=veyl-$variant.iso" \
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
