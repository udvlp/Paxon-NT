#!/bin/sh
# Puts Wine's Tahoma (tahoma.ttf, tahomabd.ttf; LGPL 2.1 or later, metric-compatible with
# Microsoft's Tahoma) and its license into <dir>, for the Linux packages. Microsoft's Tahoma is
# not free and is never shipped.
#
#   packaging/linux/wine-tahoma.sh <dir>
#
# Source, first that works:
#   1. $WINE_FONTS (a directory with tahoma.ttf and tahomabd.ttf)
#   2. the installed Wine fonts (Debian/Ubuntu package fonts-wine: /usr/share/wine/fonts)
#   3. download from Wine's source repository at tag $WINE_TAG (default below) with curl.
# Nothing of this is committed to the repository, and `cargo build` never downloads it.
set -eu
dest=${1:?usage: wine-tahoma.sh <dir>}
tag=${WINE_TAG:-wine-10.0}
base="https://gitlab.winehq.org/wine/wine/-/raw/$tag"
mkdir -p "$dest"

from=""
for d in "${WINE_FONTS:-}" /usr/share/wine/fonts /opt/wine-stable/share/wine/fonts /usr/local/share/wine/fonts; do
    if [ -n "$d" ] && [ -f "$d/tahoma.ttf" ] && [ -f "$d/tahomabd.ttf" ]; then
        from=$d
        break
    fi
done

if [ -n "$from" ]; then
    cp "$from/tahoma.ttf" "$from/tahomabd.ttf" "$dest/"
    origin="copied from $from (Wine)"
    for c in /usr/share/doc/fonts-wine/copyright /usr/share/doc/wine/copyright; do
        if [ -f "$c" ]; then cp "$c" "$dest/COPYING-wine.txt"; break; fi
    done
else
    command -v curl >/dev/null 2>&1 || { echo "wine-tahoma.sh: no Wine fonts installed and no curl" >&2; exit 1; }
    for f in tahoma.ttf tahomabd.ttf; do
        curl -fsSL "$base/fonts/$f" -o "$dest/$f"
    done
    origin="downloaded from $base/fonts/"
fi
if [ ! -f "$dest/COPYING-wine.txt" ]; then
    curl -fsSL "$base/COPYING.LIB" -o "$dest/COPYING-wine.txt" 2>/dev/null \
        || echo "Wine is licensed under the GNU LGPL 2.1 or later: https://gitlab.winehq.org/wine/wine/-/blob/master/COPYING.LIB" > "$dest/COPYING-wine.txt"
fi

cat > "$dest/README.txt" <<EOF
tahoma.ttf and tahomabd.ttf are Wine's Tahoma fonts, metric-compatible replacements for
Microsoft's Tahoma, made by the Wine project (https://www.winehq.org).
License: GNU Lesser General Public License 2.1 or later (COPYING-wine.txt).
Source code (FontForge .sfd): https://gitlab.winehq.org/wine/wine/-/tree/$tag/fonts
Origin of these files: $origin.

Paxon uses them only when the system has no Tahoma.
EOF
if command -v sha256sum >/dev/null 2>&1; then
    (cd "$dest" && sha256sum tahoma.ttf tahomabd.ttf)
fi
