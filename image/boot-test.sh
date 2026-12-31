#!/usr/bin/env bash
# Boot output/veyl.qcow2 with KVM, sign in, check for failed units and save pictures
# in output/boot/<mode>/. Look at the pictures afterwards.
#   image/boot-test.sh          sign in as the test user
#   image/boot-test.sh setup    remove the test user and go through the first start
set -euo pipefail

mode="${1:-login}"
case "$mode" in
  login | setup) ;;
  *) echo "usage: image/boot-test.sh [login|setup]" >&2; exit 64 ;;
esac

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi

# niri needs a GPU with OpenGL. QEMU gives the guest one on top of any render node
# of the host; where there is none (Docker Desktop), the vgem module provides it.
docker run --rm --privileged -v /lib/modules:/lib/modules:ro alpine \
  sh -c 'test -e /dev/kvm || modprobe kvm_intel || modprobe kvm_amd; test -e /dev/dri/renderD128 || modprobe vgem'

exec docker run --rm --init --device /dev/kvm --device /dev/dri -v "$root:/src" \
  -v "${VEYL_OUTPUT:-$root/output}:/src/output" veyl-dev:45 \
  python3 -u /src/image/test/boot.py "$mode"
