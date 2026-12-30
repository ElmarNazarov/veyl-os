#!/usr/bin/env bash
# Build the Veyl image and a disk to try it in a virtual machine.
#   image/build.sh          the image and output/veyl.qcow2 (a TEST disk with a known user)
#   image/build.sh image    only the image
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi

what="${1:-disk}"
image="${VEYL_IMAGE:-localhost/veyl-os:45}"
test_image="localhost/veyl-os-test:45"
builder="quay.io/centos-bootc/bootc-image-builder:latest"

case "$what" in
  image | disk) ;;
  *) echo "usage: image/build.sh [image|disk]" >&2; exit 64 ;;
esac

docker build -f "$root/image/Containerfile" -t "$image" \
  --build-arg "VEYL_VERSION=0.1.$(date -u +%Y%m%d%H%M)" "$root"

[ "$what" = disk ] || exit 0

docker build -f "$root/image/test/Containerfile" -t "$test_image" --build-arg "BASE=$image" "$root/image/test"

# The disk builder reads the image from container storage. Named volumes hold that
# storage, because its files cannot live on a Windows drive. They are removed at the end.
storage="veyl-disk-storage-$$"
work="veyl-disk-work-$$"
cleanup() { docker volume rm -f "$storage" "$work" >/dev/null; }
trap cleanup EXIT

docker save "$test_image" | docker run --rm -i --privileged \
  -v "$storage:/var/lib/containers/storage" --entrypoint podman "$builder" load

mkdir -p "$root/output"
docker run --rm --privileged --security-opt label=disable \
  -v "$storage:/var/lib/containers/storage" \
  -v "$work:/work" \
  -v "$root/image/test/disk.toml:/config.toml:ro" \
  -v "$root/output:/output" \
  --entrypoint sh "$builder" -euc '
    # Podman in this container needs its own cgroup level, or it has no controllers.
    mkdir /sys/fs/cgroup/builder
    echo $$ > /sys/fs/cgroup/builder/cgroup.procs
    sed "s/^/+/; s/ / +/g" /sys/fs/cgroup/cgroup.controllers > /sys/fs/cgroup/cgroup.subtree_control
    mkdir -p /work/store /work/rpmmd /work/out
    bootc-image-builder build --type qcow2 --rootfs ext4 --config /config.toml \
      --store /work/store --rpmmd /work/rpmmd --output /work/out "$1"
    cp /work/out/qcow2/disk.qcow2 /output/veyl.qcow2.part
    mv /output/veyl.qcow2.part /output/veyl.qcow2
  ' sh "$test_image"

ls -lh "$root/output/veyl.qcow2"
