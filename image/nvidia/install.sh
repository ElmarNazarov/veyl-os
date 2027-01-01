#!/usr/bin/env bash
# Add the NVIDIA driver to the image. Runs while the image is built, see image/Containerfile.
#
# /akmods is the build output of Universal Blue: the open kernel module built and signed
# for one exact Fedora kernel, and the matching driver packages of negativo17.
set -euo pipefail
here=/usr/share/veyl/nvidia
kernel="$(rpm -q kernel-core --queryformat '%{VERSION}-%{RELEASE}.%{ARCH}')"

# shellcheck source=/dev/null
. /akmods/rpms/kmods/nvidia-vars
if [ "$KERNEL_VERSION" != "$kernel" ]; then
  echo "The NVIDIA module is built for kernel $KERNEL_VERSION, the image has $kernel." >&2
  echo "Usually one of the two sources is a few hours behind. Try again later." >&2
  exit 1
fi

rpmkeys --import "$here/negativo17.asc"
rpmkeys --checksig /akmods/rpms/nvidia/*.rpm
cat > /etc/yum.repos.d/veyl-nvidia.repo <<END
[veyl-nvidia]
name=negativo17 NVIDIA
baseurl=https://negativo17.org/repos/nvidia/fedora-\$releasever/\$basearch/
gpgcheck=1
gpgkey=file://$here/negativo17.asc

# negativo17 no longer carries the container toolkit: NVIDIA publishes it itself.
[veyl-nvidia-container]
name=NVIDIA container toolkit
baseurl=https://nvidia.github.io/libnvidia-container/stable/rpm/\$basearch
repo_gpgcheck=1
gpgcheck=0
gpgkey=file://$here/nvidia-container.asc
END
packages=(/akmods/rpms/kmods/kmod-nvidia-"$kernel"-*.rpm)
for name in driver driver-libs driver-common driver-cuda driver-cuda-libs modprobe; do
  packages+=(/akmods/rpms/nvidia/nvidia-"$name"-[0-9]*.x86_64.rpm)
done
packages+=(/akmods/rpms/nvidia/nvidia-kmod-common-[0-9]*.noarch.rpm)
dnf install -y --setopt=install_weak_deps=False "${packages[@]}" \
  nvidia-driver-selinux egl-wayland egl-gbm libva-nvidia-driver nvidia-container-toolkit
rm /etc/yum.repos.d/veyl-nvidia.repo
rm "$here/nvidia-container.asc"
dnf clean all

# The package turns off nouveau on every computer. Old NVIDIA cards need it, so
# veyl-nouveau.service turns it off only where the NVIDIA driver takes the card.
sed -i '/^blacklist \(nouveau\|nova[-_]core\)$/d' /usr/lib/modprobe.d/nvidia.conf
if grep -rqsE '^blacklist (nouveau|nova[-_]core)' /usr/lib/modprobe.d /etc/modprobe.d; then
  echo 'nouveau is still turned off for every computer' >&2
  exit 1
fi

# The module must be for this kernel, from the same release as the driver, and signed with
# the key that the user is asked to trust.
serial="$(openssl x509 -inform der -in "$here/secure-boot.der" -noout -serial | sed 's/.*=//')"
driver="$(rpm -q nvidia-driver --queryformat '%{VERSION}')"
for module in nvidia nvidia-modeset nvidia-drm nvidia-uvm; do
  file="$(modinfo -k "$kernel" -F filename "$module")"
  [ "$(modinfo -F vermagic "$file" | cut -d' ' -f1)" = "$kernel" ]
  [ "$(modinfo -F version "$file")" = "$driver" ]
  [ "$(modinfo -F sig_key "$file" | tr -d :)" = "$serial" ]
done
echo "NVIDIA $driver matches kernel $kernel and is signed with key $serial"
