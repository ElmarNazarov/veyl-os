#!/usr/bin/env bash
# Build Veyl for Macs with an Apple processor. Nothing is uploaded here.
#   image/mac/build.sh rpm    only the package, output/mac/veyl-*.aarch64.rpm
#   image/mac/build.sh        the package and the folder to publish, output/mac/publish
#
# VEYL_MAC_URL   address the folder will be published at. Without it the install script
#                stops and asks for one
# VEYL_VERSION   version for a release; other builds get a "-dev" version with the time
# VEYL_OUTPUT    folder instead of output/
#
# The programs are cross-compiled. The setup scripts of other packages run under
# emulation: Docker Desktop has it built in; on Linux run once
#   docker run --privileged --rm tonistiigi/binfmt --install arm64
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi
out="${VEYL_OUTPUT:-$root/output}/mac"
tools=registry.fedoraproject.org/fedora:45
version="${VEYL_VERSION:-$("$root/dev/version.sh")-dev.$(date -u +%Y%m%d%H%M)}"
version="${version/-/\~}" # how a package says "before the release"
codex="$(sed -n 's/^ARG CODEX_VERSION=//p' "$root/image/Containerfile")"
# The official Asahi installer, published again together with the system, as its rules ask.
installer=v0.9.2
installer_sha256=484d999e53b4aef27d17c4478e49567e96842f8a6cb35c073a0df5bf0bbe8276

case "${1:-all}" in
  rpm | all) ;;
  *) echo "usage: image/mac/build.sh [rpm|all]" >&2; exit 64 ;;
esac

mkdir -p "$out"
rm -rf "$out"/veyl-*.rpm
docker build --platform linux/amd64 -f "$root/image/mac/Containerfile" \
  --build-arg "VEYL_VERSION=$version" --build-arg "CODEX_VERSION=$codex" --output "type=local,dest=$out" "$root"
[ "${1:-all}" = all ] || exit 0

rm -rf "$out/publish"
mkdir -p "$out/publish/installer"
# The module is needed to open the disk of the system, which is btrfs.
docker run --rm --log-driver none --privileged -v /lib/modules:/lib/modules:ro alpine modprobe btrfs
work="veyl-mac-build-$$"
trap 'docker volume rm -f "$work" >/dev/null' EXIT
docker run --rm --log-driver none --privileged --platform linux/amd64 \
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
