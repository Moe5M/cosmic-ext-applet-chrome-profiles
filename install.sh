#!/bin/sh
# Build and install the applet for the current user (no Flatpak).
#
#   ./install.sh              build --release and install into ~/.local
#   PREFIX=/usr ./install.sh  install into a system prefix (run with sudo)
#   ./install.sh uninstall    remove the installed files
set -eu

APP_ID=io.github.moe5m.CosmicExtAppletChromeProfiles
BIN=cosmic-ext-applet-chrome-profiles
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
PREFIX=${PREFIX:-$HOME/.local}

if [ "${1:-install}" = uninstall ]; then
    rm -f "$PREFIX/bin/$BIN" \
        "$PREFIX/share/applications/$APP_ID.desktop" \
        "$PREFIX/share/metainfo/$APP_ID.metainfo.xml" \
        "$PREFIX/share/icons/hicolor/scalable/apps/$APP_ID.svg"
    echo "Removed $APP_ID from $PREFIX"
    exit 0
fi

echo "==> building (release)"
(cd "$ROOT" && cargo build --release)

echo "==> installing to $PREFIX"
install -Dm755 "$ROOT/target/release/$BIN" "$PREFIX/bin/$BIN"
install -Dm644 "$ROOT/data/$APP_ID.desktop" "$PREFIX/share/applications/$APP_ID.desktop"
install -Dm644 "$ROOT/data/$APP_ID.metainfo.xml" "$PREFIX/share/metainfo/$APP_ID.metainfo.xml"
install -Dm644 "$ROOT/data/icons/$APP_ID.svg" "$PREFIX/share/icons/hicolor/scalable/apps/$APP_ID.svg"

echo
echo "Done. Add the applet in COSMIC Settings -> Desktop -> Panel or Dock -> Add applet"
echo "(it is listed as \"Chrome Profiles\" under \"Applets\")."
