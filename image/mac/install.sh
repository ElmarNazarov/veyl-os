#!/bin/sh
# Installs Veyl beside macOS on a Mac with an Apple processor:
#   curl -fL <address>/install | sh
# It downloads the official Asahi Linux installer and starts it with the Veyl system.
# The installer asks every question itself: nothing here answers or skips one.
# image/mac/build.sh fills in the words between @ signs.

# The whole script is read before anything runs, so a broken download does nothing.
main() {
    set -eu

    address="${VEYL_MAC_URL:-@ADDRESS@}"
    version="@INSTALLER_VERSION@"
    installer_sha256="@INSTALLER_SHA256@"
    data_sha256="@DATA_SHA256@"

    if [ "$(uname -s)" != Darwin ]; then
        echo "Veyl for Mac is installed from macOS. Run this in the Terminal of macOS." >&2
        exit 1
    fi
    case "$address" in
        https://*) ;;
        http://*) echo "Warning: $address is not encrypted. Continue only in your own home network." ;;
        *)
            echo "This copy of the script has no download address. Set one: VEYL_MAC_URL=https://..." >&2
            exit 1
            ;;
    esac
    address="${address%/}"

    export PATH="/usr/bin:/bin:/usr/sbin:/sbin"
    export LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8

    # Read by the Asahi installer. REPORT stays unset, so no statistics are sent.
    unset EXPERT REPORT REPORT_TAG || true
    export DISTRO="Veyl OS"
    export DISTRO_DOCS="$address/"
    export INSTALLER_BASE="$address/installer"
    export INSTALLER_DATA="$address/installer_data.json"
    export REPO_BASE="$address"

    folder="$(mktemp -d /tmp/veyl-install.XXXXXX)"
    cd "$folder"
    package="installer-$version.tar.gz"
    echo "Downloading the Asahi Linux installer $version ..."
    curl -fL --progress-bar -o "$package" "$INSTALLER_BASE/$package"
    curl -fsSL -o installer_data.json "$INSTALLER_DATA"
    check "$package" "$installer_sha256"
    check installer_data.json "$data_sha256"
    tar xf "$package"

    echo
    echo "The installer changes the partitions of this Mac. Make a backup first."
    echo "It needs administrator rights and may ask for your macOS password."
    if [ "$(id -u)" -eq 0 ]; then
        exec caffeinate -dis ./install.sh "$@"
    fi
    exec caffeinate -dis sudo -E ./install.sh "$@"
}

check() {
    if [ "$(shasum -a 256 "$1" | cut -d ' ' -f 1)" != "$2" ]; then
        echo "The downloaded file $1 is damaged or was changed. Nothing was installed." >&2
        exit 1
    fi
}

main "$@"
