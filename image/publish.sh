#!/usr/bin/env bash
# Sign a local Docker image and push it:
#   publish.sh <local image> <registry/name:tag> [<registry/other name:tag>...]
# Used by .github/workflows/release.yml. The signature has the form that the policy in
# image/files/etc/containers/policy.json checks on installed systems. The policy accepts a
# signature only for the name it was made for, so every further name gets its own, on the
# same digest.
# Needs SIGNING_KEY and SIGNING_PASSWORD, and TOKEN with GITHUB_ACTOR for the registry.
# PLAIN_HTTP=1 is for a test registry.
set -euo pipefail
image="$1"
target="$2"
shift 2
: "${SIGNING_KEY:?}" "${SIGNING_PASSWORD?}"

secrets="$(mktemp -d)"
trap 'rm -rf "$secrets"' EXIT
chmod 700 "$secrets"
printf '%s\n' "$SIGNING_KEY" > "$secrets/key"
printf '%s' "$SIGNING_PASSWORD" > "$secrets/password"

options=()
if [ -n "${TOKEN:-}" ]; then
  skopeo login "${target%%/*}" --username "$GITHUB_ACTOR" --password-stdin <<< "$TOKEN"
fi
[ -z "${PLAIN_HTTP:-}" ] || options+=(--dest-tls-verify=false)

# Signatures are pushed next to the image only when the registry is configured for it.
mkdir "$secrets/registries.d"
echo docker: > "$secrets/registries.d/veyl.yaml"
for name in "$target" "$@"; do
  printf '  %s:\n    use-sigstore-attachments: true\n' "${name%:*}" >> "$secrets/registries.d/veyl.yaml"
done

sign=(--sign-by-sigstore-private-key "$secrets/key" --sign-passphrase-file "$secrets/password")
skopeo --registries.d "$secrets/registries.d" copy "${options[@]}" "${sign[@]}" \
  "docker-daemon:$image" "docker://$target"
[ -z "${PLAIN_HTTP:-}" ] || options+=(--src-tls-verify=false)
for other in "$@"; do
  skopeo --registries.d "$secrets/registries.d" copy "${options[@]}" "${sign[@]}" \
    --preserve-digests --remove-signatures "docker://$target" "docker://$other"
done
