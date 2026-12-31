#!/usr/bin/env bash
# Try veyl-mouse with an emulated MX Master 3S: starts the system image with its own
# kernel in a virtual machine, with niri, veyld and the programs of this checkout. Runs on
# the host, takes a minute or two and needs an image from image/build.sh:
#   bash dev/mouse-test.sh
# VEYL_IMAGE   another image than localhost/veyl-os:45
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [ "${1:-}" != inside ]; then
  bash "$root/dev/run.sh" cargo build --locked -p veyl-mouse -p veyld -p veylctl
  cache="veyl-target-$(basename "$root" | tr -c 'a-zA-Z0-9_.\n' '-')"
  if command -v cygpath >/dev/null; then
    root="$(cygpath -m "$root")"
    export MSYS_NO_PATHCONV=1
  fi
  exec docker run --rm --init --log-driver none --device=/dev/kvm --device=/dev/dri \
    -v "$root:/src:ro" -v "$cache:/target:ro" \
    "${VEYL_IMAGE:-localhost/veyl-os:45}" bash /src/dev/mouse-test.sh inside
fi

# The container itself is the disk of the machine, which writes to its memory only.
cp /target/debug/{veyl-mouse,veyld,veylctl} /usr/bin/
install -m 0644 /src/image/files/usr/lib/systemd/user/veyl-mouse.service /usr/lib/systemd/user/
install -m 0644 /src/image/files/usr/lib/udev/rules.d/70-veyl-mouse.rules /usr/lib/udev/rules.d/
cp /src/image/files/usr/share/veyl/niri/config.kdl /usr/share/veyl/niri/
cp /src/dev/mouse_test.py /usr/libexec/veyl/
useradd --create-home tester
printf '%s\n' '[Unit]' 'After=systemd-logind.service systemd-user-sessions.service systemd-udev-settle.service' \
  'Wants=basic.target systemd-logind.service systemd-user-sessions.service systemd-udev-settle.service' '[Service]' 'Type=oneshot' \
  'ExecStart=/usr/bin/python3 -u /usr/libexec/veyl/mouse_test.py' \
  'ExecStopPost=/usr/bin/systemctl poweroff --force --force' \
  'StandardOutput=file:/dev/ttyS0' 'StandardError=inherit' 'TimeoutStartSec=150' \
  > /usr/lib/systemd/system/mouse-test.service

kernel="$(basename /usr/lib/modules/*)"
small="$(mktemp -d)"
mkdir -p "$small"/{proc,sys,dev,low,ram,new,modules}
for module in virtio_pci 9pnet_virtio 9p overlay; do
  modprobe --set-version "$kernel" --show-depends "$module" | awk '$1 == "insmod" { print $2 }'
done | awk '!seen[$0]++' | while read -r file; do
  xz -dc "$file" > "$small/modules/$(basename "$file" .xz)"
  echo "insmod /modules/$(basename "$file" .xz)"
done > "$small/load"
for program in bash mount insmod mkdir rm switch_root; do
  path="$(command -v "$program")"
  { echo "$path"; ldd "$path" | grep -o '/[^ ]*'; } | while read -r file; do
    install -D "$(readlink -f "$file")" "$small$file"
  done
done
cat > "$small/init" <<EOF
#!$(command -v bash)
export PATH=/usr/bin:/usr/sbin:/bin:/sbin
mount -t devtmpfs dev /dev
. /load
mount -t 9p -o ro,trans=virtio,version=9p2000.L,msize=1048576,cache=loose root /low
mount -t tmpfs ram /ram
mkdir /ram/up /ram/work
mount -t overlay -o lowerdir=/low,upperdir=/ram/up,workdir=/ram/work root /new
# Without this file systemd takes itself for the first process of a container.
rm -f /new/.dockerenv
exec switch_root /new /usr/lib/systemd/systemd
EOF
chmod 0755 "$small/init"
(cd "$small" && find . | cpio --quiet -o -H newc) > /tmp/initrd

qemu-system-x86_64 -enable-kvm -cpu host -smp 4 -m 3072 -nodefaults -no-reboot \
  -display egl-headless,rendernode=/dev/dri/renderD128 -vga none -device virtio-vga-gl \
  -kernel "/usr/lib/modules/$kernel/vmlinuz" -initrd /tmp/initrd \
  -append "console=ttyS0 quiet selinux=0 audit=0 systemd.show_status=0 systemd.unit=mouse-test.service" \
  -virtfs local,path=/,mount_tag=root,security_model=passthrough,readonly=on,multidevs=remap \
  -serial stdio | tee /tmp/log || true # it can crash while it turns off
grep -q '^All passed' /tmp/log
