#!/usr/bin/env bash
# Build the Veyl image, an installer, or a disk to try it in a virtual machine.
#   image/build.sh image   only the image, for every x86 PC (Macs: image/mac)
#   image/build.sh iso     the image and its installer output/veyl.iso
#   image/build.sh disk    the image and output/veyl.qcow2, a TEST disk with a known user
# "standard" or "nvidia" after image or iso is still accepted: there is one image now.
#
# VEYL_VERSION   version for a release; other builds get a "-dev" version with the time
# VEYL_IMAGE     name of the built image
# VEYL_REGISTRY  where installed systems look for updates
# VEYL_OUTPUT    folder for the finished files, output/ if not set
# NVIDIA_AKMODS  source of the NVIDIA modules, see image/Containerfile
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi

what="${1:-disk}"
case "$what:${2:-}" in
  image: | image:standard | image:nvidia | iso: | iso:standard | iso:nvidia | disk:) ;;
  *) echo "usage: image/build.sh [image|iso|disk]" >&2; exit 64 ;;
esac

image="${VEYL_IMAGE:-localhost/veyl-os:45}"
target="${VEYL_REGISTRY:-ghcr.io/elmarnazarov}/veyl-os:latest"
version="${VEYL_VERSION:-$("$root/dev/version.sh")-dev.$(date -u +%Y%m%d%H%M)}"

args=(--build-arg "VEYL_VERSION=$version")
[ -z "${NVIDIA_AKMODS:-}" ] || args+=(--build-arg "NVIDIA_AKMODS=$NVIDIA_AKMODS")
docker build --provenance=false -f "$root/image/Containerfile" -t "$image" "${args[@]}" "$root"
[ "$what" != image ] || exit 0

# The builders read images from container storage. Named volumes hold that storage,
# because its files cannot live on a Windows drive. They are removed at the end.
storage="veyl-$what-storage-$$"
work="veyl-$what-work-$$"
cleanup() { docker volume rm -f "$storage" "$work" >/dev/null; }
trap cleanup EXIT
out="${VEYL_OUTPUT:-$root/output}"
mkdir -p "$out"

# in_builder <builder image> <shell script> [arguments]: run a builder with that storage.
in_builder() {
  local builder="$1" script="$2"
  shift 2
  docker run --rm --privileged --security-opt label=disable \
    -v "$storage:/var/lib/containers/storage" -v "$work:/work" -v "$out:/output" \
    -v "$root/image/test/disk.toml:/config.toml:ro" \
    --entrypoint sh "$builder" -euc '
      # Podman in this container needs its own cgroup level, or it has no controllers.
      mkdir /sys/fs/cgroup/builder
      echo $$ > /sys/fs/cgroup/builder/cgroup.procs
      sed "s/^/+/; s/ / +/g" /sys/fs/cgroup/cgroup.controllers > /sys/fs/cgroup/cgroup.subtree_control
      mkdir -p /work/store /work/rpmmd /work/out
      '"$script" sh "$@"
}

load() {
  docker save "$1" | docker run --rm -i --privileged \
    -v "$storage:/var/lib/containers/storage" --entrypoint podman "$2" load
}

if [ "$what" = iso ]; then
  builder="ghcr.io/osbuild/image-builder-cli:latest"
  installer="localhost/veyl-installer:45"
  docker build -f "$root/image/installer/Containerfile" -t "$installer" --build-arg "TARGET=$target" \
    --build-arg "LABEL=Veyl" --build-arg "VERSION=$version" "$root/image/installer"
  # The system goes into the ISO as compressed layers, next to the installer. That needs
  # a third of the disk space of --bootc-installer-payload-ref, which unpacks it first.
  docker save "$image" | docker run --rm -i -v "$work:/work" --entrypoint sh "$builder" -euc '
    mkdir /work/saved
    tar -xC /work/saved
    skopeo copy --quiet "oci:/work/saved" "oci:/work/payload:veyl"
    rm -r /work/saved'
  isoout="$(mktemp -d "${TMPDIR:-/tmp}/veyl-iso.XXXXXX")"
  if [ "${VEYL_ISO_ENGINE:-}" = podman ]; then
    # GitHub runners: osbuild may not mount the image storage inside Docker, so the
    # builder runs in the runner's own Podman with its storage, as bootc projects do.
    docker save "$installer" | sudo podman load
    # shellcheck disable=SC2016
    sudo podman run --rm --privileged --pull=newer --security-opt label=type:unconfined_t --security-opt apparmor=unconfined \
      -v /var/lib/containers/storage:/var/lib/containers/storage -v "$isoout:/work/out" \
      --entrypoint sh "$builder" -euc '
        image-builder build --bootc-ref "$1" --bootc-default-fs ext4 \
          --output-dir /work/out --progress verbose generic-iso
      ' sh "$installer"
  else
    load "$installer" "$builder"
    # shellcheck disable=SC2016
    in_builder "$builder" '
      image-builder build --bootc-ref "$1" --bootc-default-fs ext4 \
        --cache /work/store --rpmmd-cache /work/rpmmd --output-dir /work/out --progress verbose generic-iso
      rm -rf /work/store
    ' "$installer"
  fi
  # shellcheck disable=SC2016
  docker run --rm -v "$work:/work" -v "$isoout:/isoout" -v "$out:/output" --entrypoint sh "$installer" -euc '
    xorriso -indev "$(find /work/out /isoout -name "*.iso" | head -1)" -outdev /work/veyl.iso \
      -boot_image any replay -map /work/payload /veyl-image
    implantisomd5 --force /work/veyl.iso
    cp /work/veyl.iso "/output/$1.part"
    mv "/output/$1.part" "/output/$1"
  ' sh veyl.iso
  rm -rf "$isoout" 2>/dev/null || sudo rm -rf "$isoout"
  ls -lh "$out/veyl.iso"
  exit 0
fi

builder="quay.io/centos-bootc/bootc-image-builder:latest"
test_image="localhost/veyl-os-test:45"
docker build -f "$root/image/test/Containerfile" -t "$test_image" --build-arg "BASE=$image" "$root/image/test"
load "$test_image" "$builder"
# shellcheck disable=SC2016
in_builder "$builder" '
  bootc-image-builder build --type qcow2 --rootfs ext4 --config /config.toml \
    --store /work/store --rpmmd /work/rpmmd --output /work/out "$1"
  cp /work/out/qcow2/disk.qcow2 /output/veyl.qcow2.part
  mv /output/veyl.qcow2.part /output/veyl.qcow2
' "$test_image"
ls -lh "$out/veyl.qcow2"
