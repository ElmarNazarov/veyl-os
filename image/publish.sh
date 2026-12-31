#!/usr/bin/env bash
# Sign a local Docker image and push it: publish.sh <local image> <registry/name:tag>
# Used by .github/workflows/release.yml. The signature has the form that the policy in
# image/files/etc/containers/policy.json checks on installed systems.
# Needs SIGNING_KEY and SIGNING_PASSWORD, and TOKEN with GITHUB_ACTOR for the registry.
# PLAIN_HTTP=1 is for a test registry.
set -euo pipefail
image="$1"
target="$2"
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
printf 'docker:\n  %s:\n    use-sigstore-attachments: true\n' "${target%:*}" > "$secrets/registries.d/veyl.yaml"

skopeo --registries.d "$secrets/registries.d" copy "${options[@]}" \
  --sign-by-sigstore-private-key "$secrets/key" --sign-passphrase-file "$secrets/password" \
  "docker-daemon:$image" "docker://$target"
