#!/usr/bin/env bash
# Start the finished system in an emulated ARM computer and save pictures of its screen:
#   image/mac/boot-test.sh        needs the output of image/mac/build.sh, takes long
# It shows that the kernel, the services and the login screen start. It says nothing
# about the hardware of a Mac: m1n1, U-Boot, graphics, sound and Wi-Fi are not in it.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi
out="${VEYL_OUTPUT:-$root/output}/mac"

docker build -q -t veyl-mac-test - <<'END'
FROM registry.fedoraproject.org/fedora:45
RUN dnf install -y --setopt=install_weak_deps=False \
      qemu-system-aarch64-core qemu-ui-egl-headless qemu-device-display-virtio-gpu-gl \
      qemu-device-display-virtio-gpu-pci-gl \
      edk2-aarch64 qemu-img unzip util-linux dosfstools mtools gvnc-tools mesa-dri-drivers \
    && dnf clean all
END
# As in image/boot-test.sh: a graphics device for the virtual machine to draw with.
docker run --rm --log-driver none --privileged -v /lib/modules:/lib/modules:ro alpine \
  sh -c 'test -e /dev/dri/renderD128 || modprobe vgem'
docker run --rm --init --log-driver none --device /dev/dri -v "$root:/src:ro" -v "$out:/out" \
  veyl-mac-test bash /src/image/mac/boot-test-vm.sh
