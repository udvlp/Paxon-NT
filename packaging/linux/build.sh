#!/usr/bin/env bash
# Builds the Linux packages in out/:
#   Paxon-<version>-linux-<arch>.tar.gz   to unpack anywhere:
#       paxon            the program (forms, console font and sounds built in)
#       fonts/           Wine's Tahoma (LGPL) for systems without Tahoma, see wine-tahoma.sh
#       paxon.desktop    menu entry, icons/ (16..512 px), install.sh (adds the menu entry)
#       README.txt, LICENSE.md, IBMPlexMono-LICENSE.txt (the console font Paxon Modern)
#   paxon_<version>_<debian arch>.deb      Debian/Ubuntu package (dpkg-deb):
#       /usr/bin/paxon, /usr/share/paxon/fonts, /usr/share/applications/paxon.desktop,
#       /usr/share/icons/hicolor/<size>/apps/paxon.png, /usr/share/doc/paxon
#   Paxon-<version>-<arch>.AppImage        with --appimage (appimagetool from PATH, not
#                                          downloaded by this script; APPIMAGE_RUNTIME names
#                                          a runtime file, else appimagetool fetches one)
#   paxon-<release>-1-<arch>.pkg.tar.zst   with --arch: Arch Linux/Manjaro package (Arch Linux
#                                          ARM on aarch64), the same files as the .deb plus
#                                          /usr/share/licenses/paxon (nfpm and bsdtar from
#                                          PATH, packaging/linux/nfpm.yaml)
#   paxon-<release>-1.<arch>.rpm           with --rpm: Fedora/openSUSE package, the same files
#                                          as the Arch package (nfpm from PATH)
# <arch> is that of the machine (uname -m): x86_64, aarch64 or i686 (Debian i386, 32-bit PC),
# or that of the --target: i686-unknown-linux-gnu cross-builds the i686 tar.gz and .deb on an
# x86_64 machine (the program from target/i686-unknown-linux-gnu/release). i686 has the tar.gz
# and the .deb only, no AppImage, Arch package or rpm.
#
#   packaging/linux/build.sh [--no-build] [--no-audio] [--no-deb] [--appimage] [--arch] [--rpm]
#                            [--target i686-unknown-linux-gnu]
#
# Build needs: Rust, a C toolchain, libasound2-dev (sound output, the `audio` feature of the
# services crate; --no-audio builds without it: the program then stays silent), dpkg-deb for the
# .deb (dpkg-shlibdeps, from dpkg-dev, if present, works out the library versions).
#
# At run time the program links libc, libgcc_s and (with audio) libasound; the windowing
# libraries are loaded when needed (X11: libX11, libXcursor, libXrandr, libXi, libxkbcommon-x11,
# libxcb; Wayland: libwayland-client, libwayland-cursor, libxkbcommon), as is libdbus for the
# file dialogs of xdg-desktop-portal (zenity is the fallback). The .deb lists them as
# dependencies and recommendations.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
. "$here/../version.sh"

build=1
audio=1
deb=1
appimage=0
archpkg=0
rpm=0
target=""
while [ $# -gt 0 ]; do
    case $1 in
        --no-build) build=0 ;;
        --no-audio) audio=0 ;;
        --no-deb) deb=0 ;;
        --appimage) appimage=1 ;;
        --arch) archpkg=1 ;;
        --rpm) rpm=1 ;;
        --target)
            [ $# -ge 2 ] || { echo "--target needs a target triple" >&2; exit 2; }
            target=$2
            shift
            ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
    shift
done

case $target in
    "") arch=$(uname -m) ;;
    i686-unknown-linux-gnu) arch=i686 ;;
    *) echo "unsupported target $target" >&2; exit 2 ;;
esac
case $arch in
    x86_64) debarch=amd64 ;;
    aarch64 | arm64) arch=aarch64 debarch=arm64 ;;
    i386 | i486 | i586 | i686) arch=i686 debarch=i386 ;;
    *) echo "unsupported architecture $arch" >&2; exit 1 ;;
esac
if [ $arch = i686 ] && { [ $appimage = 1 ] || [ $archpkg = 1 ] || [ $rpm = 1 ]; }; then
    echo "i686 has the tar.gz and the .deb only (no --appimage, --arch, --rpm)" >&2
    exit 2
fi
name="Paxon-$PAXON_RELEASE-linux-$arch"
out="$root/out"
stages="$out/stage/linux"
stage="$stages/$name"

if [ $build = 1 ]; then
    cargo_args=(build --release --locked -p paxon --manifest-path "$root/Cargo.toml")
    [ $audio = 1 ] && cargo_args+=(--features services/audio)
    [ -n "$target" ] && cargo_args+=(--target "$target")
    cargo "${cargo_args[@]}"
fi
exe="${CARGO_TARGET_DIR:-$root/target}${target:+/$target}/release/paxon"
[ -x "$exe" ] || { echo "missing $exe" >&2; exit 1; }

rm -rf "$stages"
mkdir -p "$stage/icons"
install -m 755 "$exe" "$stage/paxon"
strip "$stage/paxon" 2>/dev/null || true
install -m 644 "$root/LICENSE.md" "$root/resources/fonts/IBMPlexMono-LICENSE.txt" "$stage/"
sed "s/@VERSION@/$PAXON_DISPLAY/" "$here/../README.txt" > "$stage/README.txt"
install -m 644 "$here/paxon.desktop" "$stage/"
install -m 755 "$here/install.sh" "$stage/"
# AATiS USB modems: /dev/hidraw* for the user (packages install it, the tar.gz carries it)
install -m 644 "$here/70-paxon-aatis.rules" "$stage/"
for s in 16 32 64 128 256 512; do
    install -m 644 "$root/resources/icons/paxon-$s.png" "$stage/icons/"
done
sh "$here/wine-tahoma.sh" "$stage/fonts"

tar -C "$stages" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"
echo "tar.gz: $out/$name.tar.gz"

if [ $deb = 1 ]; then
    command -v dpkg-deb >/dev/null 2>&1 || { echo "dpkg-deb not found (--no-deb skips the .deb)" >&2; exit 1; }
    # the machine's own Debian architecture, unless cross-building for another
    [ -n "$target" ] || debarch=$(dpkg --print-architecture 2>/dev/null || echo "$debarch")
    pkg="$stages/deb"
    mkdir -p "$pkg/DEBIAN" "$pkg/usr/bin" "$pkg/usr/share/paxon" "$pkg/usr/share/applications" "$pkg/usr/share/doc/paxon"
    install -m 755 "$stage/paxon" "$pkg/usr/bin/paxon"
    # found by the program as ../share/paxon/fonts next to /usr/bin/paxon
    cp -r "$stage/fonts" "$pkg/usr/share/paxon/fonts"
    chmod 755 "$pkg/usr/share/paxon/fonts"
    chmod 644 "$pkg/usr/share/paxon/fonts/"*
    install -m 644 "$here/paxon.desktop" "$pkg/usr/share/applications/paxon.desktop"
    for s in 16 32 64 128 256 512; do
        mkdir -p "$pkg/usr/share/icons/hicolor/${s}x$s/apps"
        install -m 644 "$root/resources/icons/paxon-$s.png" "$pkg/usr/share/icons/hicolor/${s}x$s/apps/paxon.png"
    done
    install -m 644 "$stage/README.txt" "$pkg/usr/share/doc/paxon/README.txt"
    install -m 644 "$stage/IBMPlexMono-LICENSE.txt" "$pkg/usr/share/doc/paxon/IBMPlexMono-LICENSE.txt"
    install -Dm644 "$stage/70-paxon-aatis.rules" "$pkg/usr/lib/udev/rules.d/70-paxon-aatis.rules"
    {
        echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
        echo "Upstream-Name: Paxon"
        echo "Source: https://www.paxon.app/"
        echo
        echo "Files: *"
        echo "Copyright: 1996-2026 Ulf Haueisen"
        echo "License: MIT"
        sed -e 's/^$/./' -e 's/^/ /' "$root/LICENSE.md"
        echo
        echo "Files: usr/share/paxon/fonts/*"
        echo "Copyright: The Wine project authors"
        echo "License: LGPL-2.1+"
        echo " On Debian systems the license is in /usr/share/common-licenses/LGPL-2.1."
        echo " See /usr/share/paxon/fonts/README.txt."
        echo
        echo "Files: resources/fonts/PaxonModern.ttf"
        echo "Copyright: 2017 IBM Corp."
        echo "License: OFL-1.1"
        echo "Comment: The console font Paxon Modern (IBM Plex Mono Medium with alternate"
        echo " glyphs, renamed), built into usr/bin/paxon."
        sed -e 's/^$/./' -e 's/^/ /' "$root/resources/fonts/IBMPlexMono-LICENSE.txt"
    } > "$pkg/usr/share/doc/paxon/copyright"
    chmod 644 "$pkg/usr/share/doc/paxon/copyright"

    # Linked libraries with versions from dpkg-shlibdeps (needs a debian/control beside it);
    # without it the plain names
    depends=""
    if command -v dpkg-shlibdeps >/dev/null 2>&1; then
        shl="$stages/shlibdeps"
        mkdir -p "$shl/debian"
        printf 'Source: paxon\n\nPackage: paxon\nArchitecture: any\n' > "$shl/debian/control"
        depends=$(cd "$shl" && dpkg-shlibdeps -O "$pkg/usr/bin/paxon" 2>/dev/null | sed -n 's/^shlibs:Depends=//p') || depends=""
    fi
    if [ -z "$depends" ]; then
        depends="libc6, libgcc-s1"
        [ $audio = 1 ] && depends="$depends, libasound2t64 | libasound2"
    fi
    size=$(du -sk "$pkg/usr" | cut -f1)
    cat > "$pkg/DEBIAN/control" <<EOF
Package: paxon
Version: $PAXON_RELEASE
Architecture: $debarch
Maintainer: Ulf Haueisen <ulf@paxon.app>
Installed-Size: $size
Depends: $depends, libxkbcommon0, libx11-6 | libwayland-client0
Recommends: libx11-xcb1, libxcb1, libxcursor1, libxrandr2, libxi6, libxkbcommon-x11-0, libwayland-client0, libwayland-cursor0, libdbus-1-3, xdg-desktop-portal | zenity
Section: hamradio
Priority: optional
Homepage: https://www.paxon.app/
Description: Packet-radio terminal (AX.25 over AXUDP, KISS, 6PACK, host mode)
 Paxon is a packet-radio terminal for radio amateurs: AX.25 connections over
 AXUDP, KISS, 6PACK and host-mode TNCs, file transfer (Didadit, AutoBin, 7Plus),
 station database and remote commands. This is the Rust version of the Windows
 program of the same name.
EOF
    debfile="$out/paxon_${PAXON_RELEASE}_$debarch.deb"
    rm -f "$debfile"
    dpkg-deb --root-owner-group --build "$pkg" "$debfile"
    echo "deb: $debfile"
fi

if [ $appimage = 1 ]; then
    tool=$(command -v appimagetool || command -v appimagetool-"$arch".AppImage || true)
    [ -n "$tool" ] || { echo "appimagetool not in PATH: no AppImage" >&2; exit 1; }
    appdir="$stages/Paxon.AppDir"
    rm -rf "$appdir"
    mkdir -p "$appdir/usr/bin" "$appdir/usr/share/paxon" "$appdir/usr/share/applications" "$appdir/usr/share/icons/hicolor/256x256/apps"
    install -m 755 "$stage/paxon" "$appdir/usr/bin/paxon"
    # found by the program as ../share/paxon/fonts next to usr/bin/paxon
    cp -r "$stage/fonts" "$appdir/usr/share/paxon/fonts"
    install -m 644 "$stage/paxon.desktop" "$appdir/usr/share/applications/paxon.desktop"
    install -m 644 "$stage/paxon.desktop" "$appdir/paxon.desktop"
    install -m 644 "$stage/icons/paxon-256.png" "$appdir/usr/share/icons/hicolor/256x256/apps/paxon.png"
    install -m 644 "$stage/icons/paxon-256.png" "$appdir/paxon.png"
    cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
here=$(dirname "$(readlink -f "$0")")
exec "$here/usr/bin/paxon" "$@"
EOF
    chmod 755 "$appdir/AppRun"
    ARCH=$arch "$tool" ${APPIMAGE_RUNTIME:+--runtime-file "$APPIMAGE_RUNTIME"} "$appdir" "$out/Paxon-$PAXON_RELEASE-$arch.AppImage"
    echo "AppImage: $out/Paxon-$PAXON_RELEASE-$arch.AppImage"
fi

if [ $archpkg = 1 ] || [ $rpm = 1 ]; then
    command -v nfpm >/dev/null 2>&1 || { echo "nfpm not in PATH: no Arch or rpm package" >&2; exit 1; }
    # nfpm.yaml with the architecture of this machine (nfpm takes Go's names: amd64, arm64)
    nfpm_yaml="$stages/nfpm.yaml"
    sed "s/^arch: .*/arch: $debarch/" "$here/nfpm.yaml" > "$nfpm_yaml"
    grep -q "^arch: $debarch\$" "$nfpm_yaml"
    # the tree nfpm.yaml names, laid out like packaging/arch/PKGBUILD's package()
    tree="$stages/nfpm"
    usr="$tree/usr"
    install -Dm755 "$stage/paxon" "$usr/bin/paxon"
    mkdir -p "$usr/share/paxon"
    cp -r "$stage/fonts" "$usr/share/paxon/fonts"
    chmod 755 "$usr/share/paxon/fonts"
    chmod 644 "$usr/share/paxon/fonts/"*
    install -Dm644 "$here/paxon.desktop" "$usr/share/applications/paxon.desktop"
    for s in 16 32 64 128 256 512; do
        install -Dm644 "$root/resources/icons/paxon-$s.png" "$usr/share/icons/hicolor/${s}x$s/apps/paxon.png"
    done
    install -Dm644 "$stage/README.txt" "$usr/share/doc/paxon/README.txt"
    install -Dm644 "$root/LICENSE.md" "$usr/share/licenses/paxon/LICENSE.md"
    install -Dm644 "$stage/IBMPlexMono-LICENSE.txt" "$usr/share/licenses/paxon/IBMPlexMono-LICENSE.txt"
    install -Dm644 "$stage/70-paxon-aatis.rules" "$usr/lib/udev/rules.d/70-paxon-aatis.rules"
fi

if [ $rpm = 1 ]; then
    pkgfile="$out/paxon-$PAXON_RELEASE-1.$arch.rpm"
    rm -f "$pkgfile"
    (cd "$root" && PAXON_RELEASE=$PAXON_RELEASE nfpm package -f "$nfpm_yaml" -p rpm -t "$pkgfile")
    echo "rpm package: $pkgfile"
fi

if [ $archpkg = 1 ]; then
    pkgfile="$out/paxon-$PAXON_RELEASE-1-$arch.pkg.tar.zst"
    rm -f "$pkgfile" "$stages/nfpm.pkg.tar.zst" "$tree/.PKGINFO" "$tree/.MTREE"
    (cd "$root" && PAXON_RELEASE=$PAXON_RELEASE nfpm package -f "$nfpm_yaml" -p archlinux -t "$stages/nfpm.pkg.tar.zst")
    # nfpm gives the directories Go's directory bit in their mode (0o20000000755), so pacman
    # warns "directory permissions differ" on each. The package is made again as makepkg makes
    # it: from the same tree with nfpm's .PKGINFO, owned by root.
    command -v bsdtar >/dev/null 2>&1 || { echo "bsdtar not in PATH: no Arch package" >&2; exit 1; }
    bsdtar -xf "$stages/nfpm.pkg.tar.zst" -C "$tree" .PKGINFO
    owner=(--uid 0 --gid 0 --uname root --gname root)
    (cd "$tree" &&
        LANG=C bsdtar -czf .MTREE --format=mtree "${owner[@]}" \
            --options='!all,use-set,type,uid,gid,mode,time,size,md5,sha256,link' .PKGINFO usr &&
        LANG=C bsdtar -cf - "${owner[@]}" .MTREE .PKGINFO usr | zstd -q -c -T0 -19 > "$pkgfile")
    echo "Arch package: $pkgfile"
fi
