#!/usr/bin/env bash
# Run a command in the Veyl build container: dev/run.sh cargo test
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
image="veyl-dev:45"
# Each checkout gets its own target cache, so parallel worktrees do not clash.
cache="veyl-target-$(basename "$root" | tr -c 'a-zA-Z0-9_.\n' '-')"

if command -v cygpath >/dev/null; then
  root="$(cygpath -m "$root")"
  export MSYS_NO_PATHCONV=1
fi

if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker build -t "$image" -f "$root/dev/Containerfile" "$root/dev"
fi

exec docker run --rm --init \
  -v "$root:/src" \
  -v "veyl-cargo:/cache/cargo" \
  -v "$cache:/cache/target" \
  "$image" "$@"
