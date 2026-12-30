#!/usr/bin/env bash
# Boot output/veyl.qcow2 with KVM, log in as the test user, check for failed units
# and save output/boot/login.png and desktop.png. Look at the pictures afterwards.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi

# niri needs a GPU with OpenGL. QEMU gives the guest one on top of any render node
# of the host; where there is none (Docker Desktop), the vgem module provides it.
docker run --rm --privileged -v /lib/modules:/lib/modules:ro alpine \
  sh -c 'test -e /dev/dri/renderD128 || modprobe vgem'

exec docker run --rm --init --device /dev/kvm --device /dev/dri -v "$root:/src" veyl-dev:45 \
  python3 -u /src/image/test/boot.py
