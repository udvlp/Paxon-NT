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
default_tag=wine-10.0
tag=${WINE_TAG:-$default_tag}
base="https://gitlab.winehq.org/wine/wine/-/raw/$tag"
mkdir -p "$dest"

# SHA-256 of the downloads at $default_tag, the same as in packaging/arch/PKGBUILD.
sha_tahoma=90f1abad4da0ce03da5d2277ee75a9600ce812d37c90eab76e0838ffa7937e55
sha_tahomabd=c29342ba99a04f983193756f01eb6de946fd4d33ba0bb7061aff11e70871b6f2
sha_copying=e237fa56668030e928551ddd60f05df5fe957f75eab874bbd017e085ed722e7c

# verify <file in $dest> <sha256>: removes a downloaded file that is not the expected one.
# Another tag than the default has no known checksums and is taken unchecked, with a warning.
verify() {
    if [ "$tag" != "$default_tag" ]; then
        echo "wine-tahoma.sh: warning: $1 not verified, no checksum for WINE_TAG=$tag" >&2
        return 0
    fi
    if command -v sha256sum >/dev/null 2>&1; then
        sum=$(sha256sum "$dest/$1")
    elif command -v shasum >/dev/null 2>&1; then
        sum=$(shasum -a 256 "$dest/$1")
    else
        rm -f "$dest/$1"
        echo "wine-tahoma.sh: neither sha256sum nor shasum to verify $1" >&2
        exit 1
    fi
    sum=${sum%% *}
    sum=${sum#\\}
    if [ "$sum" != "$2" ]; then
        rm -f "$dest/$1"
        echo "wine-tahoma.sh: $1 from $base has SHA-256 $sum, expected $2" >&2
        exit 1
    fi
}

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
    verify tahoma.ttf "$sha_tahoma"
    verify tahomabd.ttf "$sha_tahomabd"
    origin="downloaded from $base/fonts/"
fi
if [ ! -f "$dest/COPYING-wine.txt" ]; then
    if command -v curl >/dev/null 2>&1 && curl -fsSL "$base/COPYING.LIB" -o "$dest/COPYING-wine.txt"; then
        verify COPYING-wine.txt "$sha_copying"
    elif [ -n "${CI:-}" ]; then
        # A package that is published carries the license text itself.
        rm -f "$dest/COPYING-wine.txt"
        echo "wine-tahoma.sh: could not get $base/COPYING.LIB" >&2
        exit 1
    else
        echo "wine-tahoma.sh: warning: could not get $base/COPYING.LIB; COPYING-wine.txt only points to it" >&2
        echo "Wine is licensed under the GNU LGPL 2.1 or later: https://gitlab.winehq.org/wine/wine/-/blob/master/COPYING.LIB" > "$dest/COPYING-wine.txt"
    fi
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
