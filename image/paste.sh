#!/usr/bin/env bash
# Type the Windows clipboard into the running VM (see run-vm.sh). Click into the
# target field in the VM first. Enter is not pressed.
set -euo pipefail

export MSYS_NO_PATHCONV=1
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
docker cp -q "$(cygpath -m "$here/test/type.py")" veyl-vm:/tmp/type.py
powershell.exe -NoProfile -Command '[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-Clipboard -Raw' |
  docker exec -i veyl-vm python3 /tmp/type.py
