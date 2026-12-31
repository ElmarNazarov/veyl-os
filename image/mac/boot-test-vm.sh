#!/usr/bin/env bash
# Runs inside the container of image/mac/boot-test.sh.
set -euo pipefail
work=/tmp/vm
log="$work/serial.log"
mkdir -p "$work" /out/boot
trap 'cp "$log" /out/boot/' EXIT
cd "$work"

# Put the parts together like the installer does on a Mac.
unzip -q /out/publish/os/veyl-*.zip
truncate -s 500M esp.img
mkfs.vfat -F 32 -i FAB4E869 esp.img >/dev/null
mcopy -s -i esp.img esp/* ::/
mib=$((1024 * 1024))
root_mib=$(($(stat -c %s root.img) / mib))
truncate -s $(((root_mib + 6000) * mib)) disk.raw
sfdisk -q disk.raw <<END
label: gpt
start=1MiB, size=500MiB, type=uefi
size=1024MiB, type=linux
type=linux
END
dd if=esp.img of=disk.raw bs=1M seek=1 conv=notrunc,sparse status=none
dd if=boot.img of=disk.raw bs=1M seek=501 conv=notrunc,sparse status=none
dd if=root.img of=disk.raw bs=1M seek=1525 conv=notrunc,sparse status=none
rm esp.img boot.img root.img

# systemd takes the test script from the virtual firmware, so the disk stays as it is.
credential() {
  printf 'type=11,value=io.systemd.credential.binary:%s=%s' "$1" "$(base64 -w0)"
}
credential systemd.extra-unit.veyl-test.service >unit <<END
[Unit]
After=multi-user.target
[Service]
ExecStart=/bin/bash -c 'echo $(base64 -w0 /src/image/mac/boot-test-guest.sh) | base64 -d | bash'
END
credential systemd.unit-dropin.multi-user.target >dropin <<'END'
[Unit]
Wants=veyl-test.service
END

cp /usr/share/edk2/aarch64/vars-template-pflash.raw vars.raw
qemu-system-aarch64 -machine virt,gic-version=3 -cpu max,pauth-impdef=on \
  -accel tcg,thread=multi -smp 6 -m 3072 \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/edk2/aarch64/QEMU_EFI-silent-pflash.raw \
  -drive if=pflash,format=raw,file=vars.raw \
  -drive if=virtio,format=raw,file=disk.raw,cache=unsafe \
  -display egl-headless,rendernode=/dev/dri/renderD128 \
  -device virtio-gpu-gl-pci,xres=1280,yres=800 -device qemu-xhci -device usb-kbd -device usb-tablet \
  -nic user,model=virtio-net-pci -vnc 127.0.0.1:0 -serial "file:$log" \
  -smbios "$(cat unit)" -smbios "$(cat dropin)" &
vm=$!

shown=
for _ in $(seq 360); do
  sleep 5
  kill -0 "$vm" 2>/dev/null || break
  for picture in login desktop; do
    if [[ "$shown" != *$picture* ]] && grep -q "TEST picture $picture" "$log"; then
      shown+=" $picture"
      gvnccapture -q 127.0.0.1:0 "/out/boot/$picture.png" || true
    fi
  done
done
if kill -0 "$vm" 2>/dev/null; then
  gvnccapture -q 127.0.0.1:0 /out/boot/timeout.png || true
  kill "$vm"
fi
grep -a TEST "$log" || true
grep -qa "TEST end" "$log"
