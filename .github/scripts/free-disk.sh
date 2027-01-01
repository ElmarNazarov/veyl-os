#!/usr/bin/env bash
# Make room on a GitHub runner for the image build, which needs about 60 GB.
# The system disk has only ~14 GB free, so drop tools the build does not use and, when the
# runner has a second, larger disk at /mnt, keep Docker's storage there.
set -euo pipefail
df -h / /mnt 2>/dev/null || true
sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache \
  /usr/local/share/boost /usr/local/share/powershell /usr/local/share/chromium \
  /usr/local/julia* /usr/share/swift /usr/local/.ghcup
docker system prune --all --force >/dev/null
sudo swapoff -a && sudo rm -f /mnt/swapfile /swapfile || true

root_free=$(df --output=avail -k / | tail -1)
mnt_free=$(df --output=avail -k /mnt 2>/dev/null | tail -1 || echo 0)
if [ "${mnt_free:-0}" -gt "$root_free" ]; then
  sudo systemctl stop docker.socket docker containerd
  for dir in docker containerd; do
    sudo mkdir -p "/mnt/$dir" "/var/lib/$dir"
    sudo rm -rf "/var/lib/${dir:?}"/*
    sudo mount --bind "/mnt/$dir" "/var/lib/$dir"
  done
  sudo systemctl start containerd docker
  sudo mkdir -p /mnt/output && sudo chown "$USER" /mnt/output
  echo "VEYL_OUTPUT=/mnt/output" >> "${GITHUB_ENV:-/dev/null}"
fi
df -h / /mnt 2>/dev/null || true
