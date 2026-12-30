#!/usr/bin/env bash
# Build Veyl for Macs with an Apple processor. Everything goes to output/mac.
#   image/mac/build.sh rpm    only the package veyl-*.aarch64.rpm
#   image/mac/build.sh        the package and the folder output/mac/publish
# The address the folder will be published at is a setting:
#   VEYL_MAC_URL=https://example.org/mac image/mac/build.sh
# Without it the install script asks for the address. Nothing is uploaded here.
#
# On a PC the build runs under emulation. Docker Desktop has it built in; on Linux run
#   docker run --privileged --rm tonistiigi/binfmt --install arm64
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi
out="$root/output/mac"
tools=registry.fedoraproject.org/fedora:45
version="${VEYL_VERSION:-0.1.$(date -u +%Y%m%d%H%M)}"
# The official Asahi installer, published again together with the system, as its rules ask.
installer=v0.9.2
installer_sha256=484d999e53b4aef27d17c4478e49567e96842f8a6cb35c073a0df5bf0bbe8276

case "${1:-all}" in
  rpm | all) ;;
  *) echo "usage: image/mac/build.sh [rpm|all]" >&2; exit 64 ;;
esac

mkdir -p "$out"
rm -rf "$out"/veyl-*.rpm
docker build --platform linux/arm64 -f "$root/image/mac/Containerfile" \
  --build-arg "VEYL_VERSION=$version" --output "type=local,dest=$out" "$root"
[ "${1:-all}" = all ] || exit 0

rm -rf "$out/publish"
mkdir -p "$out/publish/installer"
# The module is needed to open the disk of the system, which is btrfs.
docker run --rm --privileged -v /lib/modules:/lib/modules:ro alpine modprobe btrfs
work="veyl-mac-build-$$"
trap 'docker volume rm -f "$work" >/dev/null' EXIT
docker run --rm --privileged --platform linux/amd64 \
  -v "$root:/src:ro" -v "$out:/rpm:ro" -v "$out/publish:/out" -v "$work:/work" \
  "$tools" bash /src/image/mac/make-image.sh "$version"
mv "$out/publish/packages.txt" "$out/packages.txt"

package="installer-$installer.tar.gz"
curl -fsSL --proto '=https' -o "$out/publish/installer/$package" \
  "https://cdn.asahilinux.org/installer/$package"
echo "$installer_sha256  $out/publish/installer/$package" | sha256sum --check
data_sha256="$(sha256sum <"$out/publish/installer_data.json" | cut -d ' ' -f 1)"
sed -e "s|@ADDRESS@|${VEYL_MAC_URL:-}|" -e "s|@INSTALLER_VERSION@|$installer|" \
  -e "s|@INSTALLER_SHA256@|$installer_sha256|" -e "s|@DATA_SHA256@|$data_sha256|" \
  "$root/image/mac/install.sh" >"$out/publish/install"
ls -lh "$out/publish" "$out/publish/os"
