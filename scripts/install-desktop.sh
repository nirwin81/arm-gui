#!/bin/sh
# Installs a desktop entry and icon for a locally built arm-gui (Linux), so
# desktops such as KDE Plasma and GNOME show its icon in the taskbar and list
# it in the application menu. On Wayland the taskbar finds an app's icon
# through the .desktop file matching its app id (io.github.nirwin81.ArmGui).
#
# Not needed for the .deb, .rpm, Flatpak or AppImage packages, which handle
# this themselves; this is for running a build from a source checkout.
#
# Usage:
#   scripts/install-desktop.sh [path/to/arm-gui]   install (default: target/release, else target/debug)
#   scripts/install-desktop.sh --uninstall         remove what this installed
set -eu
cd "$(dirname "$0")/.."

APPID=io.github.nirwin81.ArmGui
data="${XDG_DATA_HOME:-$HOME/.local/share}"
apps="$data/applications"
icons="$data/icons/hicolor"

refresh() {
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$apps" || true
    command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$icons" || true
    # KDE: rebuild the service cache so Plasma picks up the change now.
    for k in kbuildsycoca6 kbuildsycoca5; do
        command -v $k >/dev/null 2>&1 && { $k >/dev/null 2>&1 || true; break; }
    done
}

# Entries from before the app id was io.github.nirwin81.ArmGui.
remove_old() {
    rm -f "$apps/arm-gui.desktop" "$icons/256x256/apps/arm-gui.png" "$icons/512x512/apps/arm-gui.png"
}

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$apps/$APPID.desktop" "$icons/256x256/apps/$APPID.png" "$icons/512x512/apps/$APPID.png"
    remove_old
    refresh
    echo "Removed the arm-gui desktop entry and icons."
    exit 0
fi

exe="${1:-}"
if [ -z "$exe" ]; then
    for c in target/release/arm-gui target/debug/arm-gui; do
        [ -x "$c" ] && { exe=$c; break; }
    done
fi
[ -n "$exe" ] && [ -x "$exe" ] || { echo "arm-gui executable not found; build it first (cargo build --release)." >&2; exit 1; }
exe=$(cd "$(dirname "$exe")" && pwd)/$(basename "$exe")

remove_old
mkdir -p "$apps" "$icons/256x256/apps" "$icons/512x512/apps"
cp resources/arm-gui.png "$icons/256x256/apps/$APPID.png"
cp packaging/icons/arm-gui.png "$icons/512x512/apps/$APPID.png"
sed "s|^Exec=.*|Exec=\"$exe\"|" "packaging/linux/$APPID.desktop" > "$apps/$APPID.desktop"
refresh
echo "Installed $apps/$APPID.desktop (Exec: $exe) and icons."
echo "Restart arm-gui for the taskbar icon to update."
