#!/bin/sh
# Installs Audra from this checkout, the newest code, in one step:
#
#   ./install.sh
#
# It builds the packages (packaging/build-deb.sh), then installs Audra,
# replacing the copy that's there even when the version number is the same.
# The driver package goes on when no Babyface driver is installed, or when
# the one installed is another version than this checkout's: one set up by
# hand is taken out of DKMS first (a package's own upgrade does that for
# itself). The same version is kept. Until 2026-12-10 any driver already
# there was kept, so a newer one never loaded (the owner's test of Record
# with EQ, issue #68). apt asks for your password.
set -eu

cd "$(dirname "$0")"
packaging/build-deb.sh

OUT="${CARGO_TARGET_DIR:-target}/debian"
case "$OUT" in /*) ;; *) OUT="./$OUT" ;; esac
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/app/Cargo.toml | head -n 1)
DRIVER_VERSION=$(sed -n 's/^PACKAGE_VERSION="\(.*\)"/\1/p' driver/tools/kernel/dkms.conf)
ARCH=$(dpkg --print-architecture)

set -- "$OUT/audra_${VERSION}_${ARCH}.deb"
# The versions DKMS holds ("snd-usb-babyface-pro/0.2.2, <kernel>, ...").
INSTALLED=$(dkms status -m snd-usb-babyface-pro 2>/dev/null | sed -n 's|^snd-usb-babyface-pro/\([^,:]*\)[,:].*|\1|p' | sort -u)
OLD=""
DRIVER_NEW=""
if [ -z "$INSTALLED" ]; then
    DRIVER_NEW=1
elif [ "$INSTALLED" = "$DRIVER_VERSION" ]; then
    echo "The Babyface driver $DRIVER_VERSION is already installed: keeping it."
else
    echo "Updating the Babyface driver: $(echo $INSTALLED) to $DRIVER_VERSION."
    DRIVER_NEW=1
    # Set up by hand (no package): taken out of DKMS here, or its module
    # would stay. A package's own prerm does this on upgrade.
    if ! dpkg-query -W -f='${Status}' snd-usb-babyface-pro-dkms 2>/dev/null | grep -q "ok installed"; then
        OLD=$INSTALLED
    fi
fi
if [ -n "$DRIVER_NEW" ]; then
    set -- "$@" "$OUT/snd-usb-babyface-pro-dkms_${DRIVER_VERSION}_all.deb"
fi

# apt reads a package as its own user, _apt, which can't see into a home
# folder: from here it printed "Download is performed unsandboxed as root
# ... couldn't be accessed by user '_apt'" (harmless, but it looked like an
# error; the owner, 2026-11-29). So the packages go through a folder _apt
# can read, removed afterwards.
STAGE=$(mktemp -d /tmp/audra-install.XXXXXX)
trap 'rm -rf "$STAGE"' EXIT
chmod 755 "$STAGE"
STAGED=""
for deb in "$@"; do
    cp "$deb" "$STAGE/"
    chmod 644 "$STAGE/$(basename "$deb")"
    STAGED="$STAGED $STAGE/$(basename "$deb")"
done
# shellcheck disable=SC2086
set -- $STAGED

echo
for v in $OLD; do
    [ "$v" = "$DRIVER_VERSION" ] && continue
    echo "Taking the old Babyface driver $v out of DKMS (set up by hand)."
    sudo dkms remove -m snd-usb-babyface-pro -v "$v" --all
done
echo "Installing: $*"
if ! sudo apt install --reinstall "$@"; then
    if [ -n "$OLD" ]; then
        echo "The install stopped after the old driver was taken out: run ./install.sh again." >&2
    fi
    exit 1
fi
echo
if [ -n "$DRIVER_NEW" ]; then
    # Unplugging isn't enough: the old driver stays in memory until it is
    # unloaded, and the sound system holds it (Sonnet's review, 2026-12-10).
    echo "Done. Restart the computer to load the new Babyface driver, then start Audra."
else
    echo "Done. Close Audra if it's open and start it again from the app launcher."
fi
