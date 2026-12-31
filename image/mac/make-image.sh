#!/usr/bin/env bash
# Runs inside the container of image/mac/build.sh: make-image.sh <version>.
# Takes the official Minimal image of Fedora Asahi Remix, which already has a working
# kernel, m1n1, U-Boot and firmware setup, and adds the Veyl package to its disk.
#   /src   this repository, read-only      /rpm  the folder with veyl-*.aarch64.rpm
#   /work  scratch space on Linux          /out  the result: os/<name>.zip, os.json
set -euo pipefail

version="$1"
base=fedora-45-minimal-202611011600.zip
base_url=https://fedora-asahi-remix.org/os/$base
base_sha256=61998fc2b9fc6356c70ccdead12c671a48e1bd91a9ef706d1ae54c5ec76d8670
claude_key=31DDDE24DDFAB679F42D7BD2BAA929FF1A7ECACE
mib=$((1024 * 1024))

dnf install -y --setopt=install_weak_deps=False \
  btrfs-progs unzip zip jq librsvg2-tools policycoreutils python3 systemd util-linux >/dev/null

cd /work
curl -fsSL --proto '=https' -o "$base" "$base_url"
echo "$base_sha256  $base" | sha256sum --check
rm -rf package
mkdir package
unzip -q "$base" -d package
rm "$base" package/fedora.icns

root=/mnt/veyl
cleanup() {
  cd /
  if mountpoint -q "$root"; then umount -R "$root"; fi
}
trap cleanup EXIT
mkdir -p "$root"

truncate -s 12G package/root.img
mount -o loop,subvol=root,compress=zstd:3 package/root.img "$root"
btrfs filesystem resize max "$root"
mount -o loop package/boot.img "$root/boot"
mount --bind package/esp "$root/boot/efi"
mount -t proc proc "$root/proc"
mount --bind /dev "$root/dev"
mount -t tmpfs tmpfs "$root/run"
mount -t tmpfs tmpfs "$root/tmp"

# The Claude Code repository stays: on a Mac programs are updated as packages.
install -d "$root/usr/share/veyl/keys"
curl -fsSL --proto '=https' https://downloads.claude.ai/keys/claude-code.asc \
  -o "$root/usr/share/veyl/keys/claude-code.asc"
found="$(gpg --batch --with-colons --show-keys "$root/usr/share/veyl/keys/claude-code.asc" |
  awk -F: '$1 == "fpr" { print $10 }')"
if [ "$found" != "$claude_key" ]; then
  echo "Claude Code key fingerprint is '$found', expected '$claude_key'" >&2
  exit 1
fi
printf '%s\n' '[claude-code]' 'name=Claude Code' \
  'baseurl=https://downloads.claude.ai/claude-code/rpm/stable' \
  'gpgcheck=1' 'repo_gpgcheck=1' 'gpgkey=file:///usr/share/veyl/keys/claude-code.asc' \
  >"$root/etc/yum.repos.d/claude-code.repo"
rpm --root "$root" --import "$root/usr/share/veyl/keys/claude-code.asc"
# dnf looks for the key of a repository here, not in the new system.
mkdir -p /usr/share/veyl
ln -sfn "$root/usr/share/veyl/keys" /usr/share/veyl/keys

# This container's dnf does the work; only the scripts of the packages are emulated.
# The package of Veyl itself has no signature yet, see docs/mac.md.
cp /rpm/veyl-*.aarch64.rpm /tmp/
dnf install -y --installroot="$root" --forcearch=aarch64 --releasever=45 \
  --setopt=install_weak_deps=False --setopt=localpkg_gpgcheck=0 \
  /tmp/veyl-*.aarch64.rpm claude-code
dnf clean all --installroot="$root"

# Settings that belong to other packages, so the Veyl package cannot carry them.
cp -r /src/image/files/etc/greetd /src/image/files/etc/xdg "$root/etc/"
# The start files were made before Veyl was added and still set the name "fedora".
echo veyl >"$root/etc/hostname"
sed -i 's/^GRUB_DISTRIBUTOR=.*/GRUB_DISTRIBUTOR="Veyl OS"/' "$root/etc/default/grub"
sed -i 's/^title Fedora Linux Asahi Remix/title Veyl OS/' "$root"/boot/loader/entries/*.conf
systemctl --root="$root" enable greetd.service veyl-first-user.socket bluetooth.service
# The login screen of Veyl asks for the first user, not the text questions of Fedora.
rm -f "$root/etc/reconfigSys"
systemctl --root="$root" disable initial-setup.service
systemctl --root="$root" disable sshd.service
systemctl --root="$root" set-default graphical.target

# Checks, with the programs of the image itself.
chroot "$root" sh -euc '
  command -v nmcli busctl qs veyld veylctl claude codex bwrap notify-send npx uvx python3
  claude --version
  CODEX_HOME=/nonexistent codex --version
  veylctl --help >/dev/null
  niri validate --config /usr/share/veyl/niri/config.kdl
  niri validate --config /usr/share/veyl/niri/greeter.kdl
  grep "^PRETTY_NAME=\"Veyl OS" /etc/os-release'
rpm --root "$root" -qa --qf '%{name} %{version}-%{release} %{license}\n' | sort >/out/packages.txt

rm -rf "$root"/var/log/dnf* "$root"/var/cache/libdnf5
echo uninitialized >"$root/etc/machine-id"
umount "$root/tmp" "$root/run" "$root/dev" "$root/proc" "$root/boot/efi"
# The kernel of the build computer has no SELinux, so nothing has set the labels.
setfiles -F -r "$root" "$root/etc/selinux/targeted/contexts/files/file_contexts" "$root"
umount "$root/boot"

# Make the disk small again. It grows to its partition when the Mac starts it.
btrfs balance start -dusage=60 -musage=60 "$root" >/dev/null
min="$(btrfs inspect-internal min-dev-size "$root" | awk '{ print $1 }')"
size=$(((min / mib + 1024) * mib))
btrfs filesystem resize "$size" "$root"
fstrim "$root"
umount "$root"
truncate -s "$size" package/root.img
btrfs check --readonly package/root.img >/dev/null

mkdir -p icon
for px in 128 256 512; do
  rsvg-convert -w "$px" -h "$px" /src/image/mac/icon.svg -o "icon/$px.png"
done
python3 - package/veyl.icns <<'PY'
import struct, sys
parts = b""
for kind, px in ((b"ic07", 128), (b"ic08", 256), (b"ic09", 512)):
    png = open(f"icon/{px}.png", "rb").read()
    parts += kind + struct.pack(">I", len(png) + 8) + png
open(sys.argv[1], "wb").write(b"icns" + struct.pack(">I", len(parts) + 8) + parts)
PY

mkdir -p /out/os
name="veyl-$version.zip"
rm -f "$name"
(cd package && zip -q -r "../$name" .)
cp "$name" "/out/os/$name.part"
mv "/out/os/$name.part" "/out/os/$name"

# The same fields as in Fedora's installer data for the Minimal image.
jq -n --arg version "$version" --arg package "$name" \
  --arg root "$(stat -c %s package/root.img)B" --arg boot "$(stat -c %s package/boot.img)B" '{
  os_list: [{
    name: "Veyl OS \($version)",
    default_os_name: "Veyl OS",
    boot_object: "m1n1.bin",
    next_object: "m1n1/boot.bin",
    package: $package,
    icon: "veyl.icns",
    supported_fw: ["12.3", "12.3.1", "13.5", "14.8.3"],
    extras: [],
    partitions: [
      { name: "EFI", type: "EFI", size: "524288000B", format: "fat", volume_id: "0xfab4e869",
        copy_firmware: true, copy_installer_data: true, source: "esp" },
      { name: "Boot", type: "Linux", size: $boot, image: "boot.img" },
      { name: "Root", type: "Linux", size: $root, expand: true, image: "root.img" }
    ]
  }]
}' >/out/installer_data.json
