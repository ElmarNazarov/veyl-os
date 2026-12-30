#!/usr/bin/env bash
# Boot a small Linux image through crates/veyl-vms. Runs inside the build container:
#   VEYL_DEV_ARGS="--device=/dev/kvm --security-opt=seccomp=unconfined" \
#     bash dev/run.sh bash dev/vm-boot-test.sh
# passt and libvirt need user namespaces, which Docker's default filter refuses.
set -euo pipefail

version=3.25.1
sum=898a1dbca84095f8d154feb34c190d2e7d0c158057bf4013b41b666212d57352
work="$(mktemp -d)"
chmod 0755 "$work"

curl -fsSL --proto '=https' -o "$work/alpine.iso" \
  "https://dl-cdn.alpinelinux.org/alpine/v${version%.*}/releases/x86_64/alpine-virt-$version-x86_64.iso"
echo "$sum  $work/alpine.iso" | sha256sum --check --quiet

test_binary="$(cargo test --locked -p veyl-vms --test boot --no-run --message-format=json \
  | jq -r 'select(.executable != null and .target.name == "boot") | .executable')"
install -m 0755 "$test_binary" "$work/boot"

# libvirt's session mode is for ordinary users, so the test is one.
useradd --create-home tester
chmod 0666 /dev/kvm
install -d -m 0700 -o tester /run/user/tester
exec setpriv --reuid=tester --regid=tester --init-groups --reset-env \
  env XDG_RUNTIME_DIR=/run/user/tester VEYL_TEST_ISO="$work/alpine.iso" \
  "$work/boot" --ignored --nocapture
