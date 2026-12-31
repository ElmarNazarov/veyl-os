#!/usr/bin/env bash
# Try the test disk by hand in a browser: http://127.0.0.1:6080/vnc.html?autoconnect=1&resize=scale
# Log in as tester with the password veyl-test. Ctrl+C stops the VM.
# Changes are kept in a Docker volume; `docker volume rm veyl-vm` starts fresh.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi

docker build -q -t veyl-vm:45 - <<'END'
FROM veyl-dev:45
RUN dnf install -y --setopt=install_weak_deps=False novnc python3-websockify && dnf clean all
END

docker run --rm --privileged -v /lib/modules:/lib/modules:ro alpine \
  sh -c 'test -e /dev/kvm || modprobe kvm_intel || modprobe kvm_amd; test -e /dev/dri/renderD128 || modprobe vgem'

echo "Open http://127.0.0.1:6080/vnc.html?autoconnect=1&resize=scale  (tester / veyl-test)"
# The ports are published on this computer only.
exec docker run --rm --init --name veyl-vm --device /dev/kvm --device /dev/dri \
  -p 127.0.0.1:6080:6080 -v "$root:/src:ro" -v veyl-vm:/vm veyl-vm:45 \
  bash -c 'websockify --web /usr/share/novnc 6080 127.0.0.1:5900 >/dev/null 2>&1 &
    exec bash /src/image/test/vm.sh "/vm/$(stat -c %Y /src/output/veyl.qcow2).qcow2" \
      -nic user,model=virtio-net-pci -vnc 127.0.0.1:0'
