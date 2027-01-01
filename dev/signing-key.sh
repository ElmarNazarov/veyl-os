#!/usr/bin/env bash
# Create the key that signs Veyl releases, once: dev/signing-key.sh
# The private part goes to ~/veyl-signing-key, outside the repository. The public part is
# copied to image/files/usr/share/veyl/keys/veyl-os.pub, to be committed. See docs/release.md.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
public="$root/image/files/usr/share/veyl/keys/veyl-os.pub"
keys="${VEYL_KEY_DIR:-$HOME/veyl-signing-key}"

if [ -e "$public" ] || [ -e "$keys/veyl-os.private" ]; then
  echo "A key exists already ($public or $keys/veyl-os.private). Nothing was changed." >&2
  exit 1
fi

mkdir -p "$keys"
chmod 700 "$keys"
echo "Choose a password for the key (not empty: GitHub cannot keep an empty secret)."
echo "Keep it with the key, for example in a password manager."
if command -v skopeo >/dev/null; then
  (cd "$keys" && skopeo generate-sigstore-key --output-prefix veyl-os)
else
  podman run --rm -it --security-opt label=disable -v "$keys:/k" -w /k \
    quay.io/skopeo/stable generate-sigstore-key --output-prefix veyl-os
fi
chmod 600 "$keys/veyl-os.private"

mkdir -p "$(dirname "$public")"
chmod 755 "$(dirname "$public")"
install -m 644 "$keys/veyl-os.pub" "$public"
cat <<EOF

Done.
  Private key: $keys/veyl-os.private (never commit it, never share it)
  Public key:  $public (commit this one)

Next, on GitHub: Settings, Environments, environment "release", two secrets:
  VEYL_SIGNING_KEY       the whole text of $keys/veyl-os.private
  VEYL_SIGNING_PASSWORD  the password you just chose
EOF
