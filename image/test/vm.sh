#!/usr/bin/env bash
# Start the VM inside a veyl-dev container: vm.sh <overlay disk> [more QEMU options].
# Changes go to the overlay, output/veyl.qcow2 itself stays as it was built.
set -euo pipefail
disk="$1"
shift

[ -e "$disk" ] || qemu-img create -q -f qcow2 -F qcow2 -b /src/output/veyl.qcow2 "$disk"
cp /usr/share/edk2/ovmf/OVMF_VARS.fd /tmp/vars.fd

exec qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 4096 \
  -display egl-headless,rendernode=/dev/dri/renderD128 \
  -vga none -device virtio-vga-gl,xres=1280,yres=800 -device virtio-tablet-pci \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/edk2/ovmf/OVMF_CODE.fd \
  -drive if=pflash,format=raw,file=/tmp/vars.fd \
  -drive "if=virtio,format=qcow2,file=$disk" \
  "$@"
