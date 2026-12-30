#!/usr/bin/env bash
# Run a command in the Veyl build container: dev/run.sh cargo test
# After a change of dev/Containerfile remove the old image: docker rmi veyl-dev:45
# VEYL_DEV_IMAGE   another tag, for trying a changed dev/Containerfile
# VEYL_DEV_ARGS    more arguments for docker run, for example --device=/dev/kvm
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
image="${VEYL_DEV_IMAGE:-veyl-dev:45}"
# Each checkout gets its own target cache, so parallel worktrees do not clash.
cache="veyl-target-$(basename "$root" | tr -c 'a-zA-Z0-9_.\n' '-')"

if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi

if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker build -t "$image" -f "$root/dev/Containerfile" "$root/dev"
fi

read -ra extra <<< "${VEYL_DEV_ARGS:-}"
exec docker run --rm --init "${extra[@]}" \
  -v "$root:/src" \
  -v "veyl-cargo:/cache/cargo" \
  -v "$cache:/cache/target" \
  "$image" "$@"
