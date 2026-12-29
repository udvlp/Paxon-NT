#!/bin/sh
# Adds Paxon from this unpacked directory to the current user's application menu
# (~/.local/share/applications, icons in ~/.local/share/icons). The program stays here.
#   ./install.sh            install
#   ./install.sh --remove   remove the menu entry and icons again
set -eu
here=$(cd "$(dirname "$0")" && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}

if [ "${1:-}" = "--remove" ]; then
    rm -f "$data/applications/paxon.desktop"
    for s in 16 32 64 128 256 512; do
        rm -f "$data/icons/hicolor/${s}x${s}/apps/paxon.png"
    done
    echo "Paxon menu entry removed"
    exit 0
fi

mkdir -p "$data/applications"
for s in 16 32 64 128 256 512; do
    mkdir -p "$data/icons/hicolor/${s}x${s}/apps"
    cp "$here/icons/paxon-$s.png" "$data/icons/hicolor/${s}x${s}/apps/paxon.png"
done
# (what sed reads as more than itself in a replacement)
program=$(printf '%s' "$here/paxon" | sed 's/[\\&|]/\\&/g')
sed "s|^Exec=.*|Exec=\"$program\"|" "$here/paxon.desktop" > "$data/applications/paxon.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$data/applications" || true
echo "Paxon added to the application menu (program in $here)"
