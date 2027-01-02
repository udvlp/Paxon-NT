#!/usr/bin/env bash
# Builds the Linux packages in out/:
#   Paxon-<version>-linux-<arch>.tar.gz   to unpack anywhere:
#       paxon            the window (forms, fonts and sounds built in)
#       paxon-core       the core (ports, connections; the window starts it, or a service)
#       paxon.desktop    menu entry, icons/ (16..512 px), install.sh (adds the menu entry)
#       70-paxon-aatis.rules, README.txt, LICENSE.md, IBMPlexMono-LICENSE.txt (the console
#       font Paxon Modern), Selawik-LICENSE.txt (the dialog font Selawik)
#   Two packages each for Debian/Ubuntu (dpkg-deb), Fedora/openSUSE (--rpm) and Arch Linux/
#   Manjaro (--arch; Arch Linux ARM on aarch64), from the trees in out/stage/linux/pkg:
#     paxon-core: /usr/bin/paxon-core, the systemd units (system and user), sysusers.d and
#       tmpfiles.d (the account paxon and /var/lib/paxon), the udev rule, the man page, the guide PAXNET.md
#       with its examples (/usr/share/doc/paxon-core); needs only glibc, libgcc and libasound, so it installs without a desktop. postinst/prerm
#       (paxon-core.postinst, paxon-core.prerm) restart a running service on an update and
#       switch it off on removal, but never switch it on.
#       paxon-core.preinst (.deb) keeps the old files for postinst to compare.
#     paxon: /usr/bin/paxon, the menu entry and icons; needs paxon-core of exactly its version,
#       the .deb of its version or a newer one: with "=", apt removed paxon when somebody
#       installed the .deb of a newer paxon-core alone.
#   paxon-core_<version>_<debian arch>.deb, paxon_<version>_<debian arch>.deb
#   Paxon-<version>-<arch>.AppImage        with --appimage, both programs (appimagetool from
#                                          PATH, not downloaded by this script;
#                                          APPIMAGE_RUNTIME names a runtime file, else
#                                          appimagetool fetches one)
#   paxon-core-<release>-1-<arch>.pkg.tar.zst, paxon-<release>-1-<arch>.pkg.tar.zst
#                                          with --arch (nfpm and bsdtar from PATH,
#                                          packaging/linux/nfpm-core.yaml and nfpm.yaml)
#   paxon-core-<release>-1.<arch>.rpm, paxon-<release>-1.<arch>.rpm
#                                          with --rpm (nfpm from PATH)
# <arch> is that of the machine (uname -m): x86_64, aarch64, i686 (Debian i386, 32-bit PC) or
# armv7 (Debian armhf, 32-bit ARM: Raspberry Pi OS 32-bit), or that of the --target:
# i686-unknown-linux-gnu and armv7-unknown-linux-gnueabihf cross-build the tar.gz and .debs on
# an x86_64 machine (the programs from target/<target>/dist; armv7 with arm-linux-gnueabihf-gcc,
# for the libasound2 of Debian 12 armhf and the libasound2t64 of Debian 13 and later, whose
# timestamps have 64-bit time_t: third_party/alsa). i686 and armv7 have the tar.gz and the .debs
# only, no AppImage, Arch package or rpm.
#
#   packaging/linux/build.sh [--no-build] [--no-audio] [--no-deb] [--appimage] [--arch] [--rpm]
#                            [--target i686-unknown-linux-gnu|armv7-unknown-linux-gnueabihf]
#
# Build needs: Rust, a C toolchain, libasound2-dev (sound, the `audio` feature of the services
# crate; --no-audio builds without it: the programs then stay silent and the soundmodem has no
# sound card), dpkg-deb for the .debs (dpkg-shlibdeps, from dpkg-dev, if present, works out the
# library versions).
#
# At run time both programs link libc, libgcc_s and (with audio) libasound. The window loads
# the windowing libraries when needed (X11: libX11, libXcursor, libXrandr, libXi,
# libxkbcommon-x11, libxcb; Wayland: libwayland-client, libwayland-cursor, libxkbcommon), as
# is libdbus for the file dialogs of xdg-desktop-portal (zenity is the fallback). It runs pkexec
# to install a new version of the packages. The .deb of paxon lists them as dependencies and
# recommendations. The AppImage cannot: it has those few of them that a system may lack
# ($appimage_libs, taken from this machine), and uses each only where the system has none (the
# two of libxkbcommon together).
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
    armv7-unknown-linux-gnueabihf) arch=armv7 ;;
    *) echo "unsupported target $target" >&2; exit 2 ;;
esac
case $arch in
    x86_64) debarch=amd64 ;;
    aarch64 | arm64) arch=aarch64 debarch=arm64 ;;
    i386 | i486 | i586 | i686) arch=i686 debarch=i386 ;;
    armv7 | armv7l | armv8l) arch=armv7 debarch=armhf ;;
    *) echo "unsupported architecture $arch" >&2; exit 1 ;;
esac
if { [ $arch = i686 ] || [ $arch = armv7 ]; } && { [ $appimage = 1 ] || [ $archpkg = 1 ] || [ $rpm = 1 ]; }; then
    echo "$arch has the tar.gz and the .debs only (no --appimage, --arch, --rpm)" >&2
    exit 2
fi
name="Paxon-$PAXON_RELEASE-linux-$arch"
out="$root/out"
stages="$out/stage/linux"
stage="$stages/$name"

if [ $build = 1 ]; then
    cargo_args=(build --profile dist --locked -p paxon -p paxon-core --manifest-path "$root/Cargo.toml")
    [ $audio = 1 ] && cargo_args+=(--features services/audio)
    [ -n "$target" ] && cargo_args+=(--target "$target")
    cargo "${cargo_args[@]}"
fi
bin="${CARGO_TARGET_DIR:-$root/target}${target:+/$target}/dist"
for program in paxon paxon-core; do
    [ -x "$bin/$program" ] || { echo "missing $bin/$program" >&2; exit 1; }
done

rm -rf "$stages"
mkdir -p "$stage/icons"
for program in paxon paxon-core; do
    install -m 755 "$bin/$program" "$stage/$program"
    strip "$stage/$program" 2>/dev/null || true
done
install -m 644 "$root/LICENSE.md" "$root/resources/fonts/IBMPlexMono-LICENSE.txt" \
    "$root/resources/fonts/Selawik-LICENSE.txt" "$stage/"
sed "s/@VERSION@/$PAXON_DISPLAY/" "$here/../README.txt" > "$stage/README.txt"
install -m 644 "$here/paxon.desktop" "$stage/"
install -m 755 "$here/install.sh" "$stage/"
# AATiS USB modems: /dev/hidraw* for the user (packages install it, the tar.gz carries it)
install -m 644 "$here/70-paxon-aatis.rules" "$stage/"
for s in 16 32 64 128 256 512; do
    install -m 644 "$root/resources/icons/paxon-$s.png" "$stage/icons/"
done

tar -C "$stages" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"
echo "tar.gz: $out/$name.tar.gz"

# The installed files of the two packages, for dpkg-deb and nfpm alike (nfpm takes usr/ of
# each); /usr/share/licenses is Arch's and Fedora's place, the .debs have the copyright file.
pkgs="$stages/pkg"
core="$pkgs/paxon-core"
client="$pkgs/paxon"
install -Dm755 "$stage/paxon-core" "$core/usr/bin/paxon-core"
install -Dm644 "$here/paxon-core.service" "$core/usr/lib/systemd/system/paxon-core.service"
install -Dm644 "$here/paxon-core.user.service" "$core/usr/lib/systemd/user/paxon-core.service"
# the update helper (root), for a window on another computer that asks for a newer release
install -Dm644 "$here/paxon-core-update.path" "$core/usr/lib/systemd/system/paxon-core-update.path"
install -Dm644 "$here/paxon-core-update.service" "$core/usr/lib/systemd/system/paxon-core-update.service"
install -Dm644 "$here/paxon-core.sysusers" "$core/usr/lib/sysusers.d/paxon.conf"
install -Dm644 "$here/paxon-core.tmpfiles" "$core/usr/lib/tmpfiles.d/paxon.conf"
# the core opens the devices
install -Dm644 "$here/70-paxon-aatis.rules" "$core/usr/lib/udev/rules.d/70-paxon-aatis.rules"
install -Dm644 "$stage/README.txt" "$core/usr/share/doc/paxon-core/README.txt"
# PaxNet without a desktop: the guide and its settings files
install -Dm644 -t "$core/usr/share/doc/paxon-core" "$root/PAXNET.md" "$root/PAXNET.de.md"
install -Dm644 -t "$core/usr/share/doc/paxon-core/examples" "$root"/packaging/examples/*.toml
install -Dm644 "$here/paxon-core.1" "$core/usr/share/man/man1/paxon-core.1"
install -Dm644 "$root/LICENSE.md" "$core/usr/share/licenses/paxon-core/LICENSE.md"

install -Dm755 "$stage/paxon" "$client/usr/bin/paxon"
install -Dm644 "$here/paxon.desktop" "$client/usr/share/applications/paxon.desktop"
for s in 16 32 64 128 256 512; do
    install -Dm644 "$root/resources/icons/paxon-$s.png" "$client/usr/share/icons/hicolor/${s}x$s/apps/paxon.png"
done
install -Dm644 "$stage/README.txt" "$client/usr/share/doc/paxon/README.txt"
install -Dm644 "$root/LICENSE.md" "$client/usr/share/licenses/paxon/LICENSE.md"
install -Dm644 "$stage/IBMPlexMono-LICENSE.txt" "$client/usr/share/licenses/paxon/IBMPlexMono-LICENSE.txt"
install -Dm644 "$stage/Selawik-LICENSE.txt" "$client/usr/share/licenses/paxon/Selawik-LICENSE.txt"

if [ $deb = 1 ]; then
    command -v dpkg-deb >/dev/null 2>&1 || { echo "dpkg-deb not found (--no-deb skips the .debs)" >&2; exit 1; }
    # the machine's own Debian architecture, unless cross-building for another
    [ -n "$target" ] || debarch=$(dpkg --print-architecture 2>/dev/null || echo "$debarch")

    # A package's tree for dpkg-deb: the files without usr/share/licenses, the copyright file
    # with the MIT license and, for paxon, the fonts' licenses.
    deb_tree() { # <package>
        local tree="$stages/deb/$1"
        mkdir -p "$tree/DEBIAN"
        cp -a "$pkgs/$1/usr" "$tree/"
        rm -rf "$tree/usr/share/licenses"
        {
            echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
            echo "Upstream-Name: Paxon"
            echo "Source: https://www.paxon.app/"
            echo
            echo "Files: *"
            echo "Copyright: 1996-2027 Ulf Haueisen"
            echo "License: MIT"
            sed -e 's/^$/./' -e 's/^/ /' "$root/LICENSE.md"
            if [ "$1" = paxon ]; then
                echo
                echo "Files: resources/fonts/PaxonModern.ttf"
                echo "Copyright: 2017 IBM Corp."
                echo "License: OFL-1.1"
                echo "Comment: The console font Paxon Modern (IBM Plex Mono Medium with alternate"
                echo " glyphs, renamed), built into usr/bin/paxon."
                sed -e 's/^$/./' -e 's/^/ /' "$root/resources/fonts/IBMPlexMono-LICENSE.txt"
                echo
                echo "Files: resources/fonts/Selawik.ttf resources/fonts/Selawik-Bold.ttf"
                echo "Copyright: 2015 Microsoft Corporation"
                echo "License: OFL-1.1"
                echo "Comment: The dialog font Selawik (Reserved Font Name Selawik), built into"
                echo " usr/bin/paxon."
                sed -e 's/^$/./' -e 's/^/ /' "$root/resources/fonts/Selawik-LICENSE.txt"
            fi
        } > "$tree/usr/share/doc/$1/copyright"
        chmod 644 "$tree/usr/share/doc/$1/copyright"
        if [ "$1" = paxon ]; then
            install -m 644 "$stage/IBMPlexMono-LICENSE.txt" "$stage/Selawik-LICENSE.txt" \
                "$tree/usr/share/doc/paxon/"
        fi
    }

    # Linked libraries with versions from dpkg-shlibdeps (needs a debian/control beside it);
    # without it the plain names
    shlibdeps() { # <program>
        local depends=""
        if command -v dpkg-shlibdeps >/dev/null 2>&1; then
            local shl="$stages/shlibdeps"
            mkdir -p "$shl/debian"
            printf 'Source: paxon\n\nPackage: paxon\nArchitecture: any\n' > "$shl/debian/control"
            # cross-built for ARM: the host's objdump does not read the program, and the
            # libraries are looked up as armhf ones
            local cross=()
            if [ "$target" = armv7-unknown-linux-gnueabihf ]; then
                cross=(env DEB_HOST_ARCH=armhf "OBJDUMP=$(command -v arm-linux-gnueabihf-objdump || echo objdump)")
            fi
            depends=$(cd "$shl" && "${cross[@]}" dpkg-shlibdeps -O "$1" 2>/dev/null | sed -n 's/^shlibs:Depends=//p') || depends=""
        fi
        if [ -z "$depends" ]; then
            depends="libc6, libgcc-s1"
            [ $audio = 1 ] && depends="$depends, libasound2t64 | libasound2"
        elif [ $arch = armv7 ]; then
            # On armhf libasound2t64 (Debian 13 on) does not provide libasound2, as its time_t is
            # another; the program runs with either (third_party/alsa), whichever it was built with.
            depends=$(sed -E 's/libasound2(t64)?( \([^)]*\))?/libasound2t64 | libasound2\2/' <<< "$depends")
        fi
        echo "$depends"
    }

    deb_tree paxon-core
    tree="$stages/deb/paxon-core"
    install -m 755 "$here/paxon-core.preinst" "$tree/DEBIAN/preinst"
    install -m 755 "$here/paxon-core.postinst" "$tree/DEBIAN/postinst"
    install -m 755 "$here/paxon-core.prerm" "$tree/DEBIAN/prerm"
    # Up to 4.0.4034 the udev rule was paxon's.
    cat > "$tree/DEBIAN/control" <<EOF
Package: paxon-core
Version: $PAXON_RELEASE
Architecture: $debarch
Maintainer: Ulf Haueisen <ulf@paxon.app>
Installed-Size: $(du -sk "$tree/usr" | cut -f1)
Depends: $(shlibdeps "$tree/usr/bin/paxon-core")
Breaks: paxon (<< 4.0.4035)
Replaces: paxon (<< 4.0.4035)
Section: hamradio
Priority: optional
Homepage: https://www.paxon.app/
Description: Packet-radio terminal, the core without windows
 The core of Paxon NT: ports (AXUDP, KISS, 6PACK, host-mode TNCs, soundmodem),
 AX.25 connections, file transfer and remote commands. The window (package
 paxon) starts it, or it runs as a service (paxon-core --install-service), also
 on a computer without a desktop, and windows connect to it over the network.
EOF
    debfile="$out/paxon-core_${PAXON_RELEASE}_$debarch.deb"
    rm -f "$debfile"
    dpkg-deb --root-owner-group --build "$tree" "$debfile"
    echo "deb: $debfile"

    deb_tree paxon
    tree="$stages/deb/paxon"
    cat > "$tree/DEBIAN/control" <<EOF
Package: paxon
Version: $PAXON_RELEASE
Architecture: $debarch
Maintainer: Ulf Haueisen <ulf@paxon.app>
Installed-Size: $(du -sk "$tree/usr" | cut -f1)
Depends: paxon-core (>= $PAXON_RELEASE), $(shlibdeps "$tree/usr/bin/paxon"), libxkbcommon0, libx11-6 | libwayland-client0
Recommends: libx11-xcb1, libxcb1, libxcursor1, libxrandr2, libxi6, libxkbcommon-x11-0, libwayland-client0, libwayland-cursor0, libdbus-1-3, xdg-desktop-portal | zenity, pkexec | policykit-1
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
    dpkg-deb --root-owner-group --build "$tree" "$debfile"
    echo "deb: $debfile"
fi

if [ $appimage = 1 ]; then
    tool=$(command -v appimagetool || command -v appimagetool-"$arch".AppImage || true)
    [ -n "$tool" ] || { echo "appimagetool not in PATH: no AppImage" >&2; exit 1; }
    appdir="$stages/Paxon.AppDir"
    rm -rf "$appdir"
    mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" "$appdir/usr/share/icons/hicolor/256x256/apps"
    install -m 755 "$stage/paxon" "$stage/paxon-core" "$appdir/usr/bin/"
    install -m 644 "$stage/paxon.desktop" "$appdir/usr/share/applications/paxon.desktop"
    install -m 644 "$stage/paxon.desktop" "$appdir/paxon.desktop"
    install -m 644 "$stage/icons/paxon-256.png" "$appdir/usr/share/icons/hicolor/256x256/apps/paxon.png"
    install -m 644 "$stage/icons/paxon-256.png" "$appdir/paxon.png"
    # The AppStream metadata: the AppImage catalog (appimage.github.io) takes the description and
    # the picture from it. It looks for the older ending .appdata.xml.
    install -D -m 644 "$here/app.paxon.Paxon.metainfo.xml" \
        "$appdir/usr/share/metainfo/app.paxon.Paxon.appdata.xml"
    # The window, or the core: with --core (Paxon.AppImage --core --install-service ...) and
    # with --service, which the service set up from the AppImage runs (ExecStart is the
    # AppImage's file).
    # The windowing libraries, each in a folder of its own, with its license. libX11, libxcb and
    # libwayland-client are the system's in every AppImage (AppImage's excludelist).
    appimage_libs="libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1 libXcursor.so.1
        libXrender.so.1 libXfixes.so.3 libXrandr.so.2 libXext.so.6 libXi.so.6
        libwayland-cursor.so.0"
    # (as ldconfig names the architecture)
    case $arch in
        x86_64) abi='libc6,x86-64' ;;
        aarch64) abi='libc6,AArch64' ;;
    esac
    ldcache=$(PATH="$PATH:/usr/sbin:/sbin" ldconfig -p)
    for lib in $appimage_libs; do
        file=$(awk -v lib="$lib" -v abi="($abi" \
            '$1 == lib && index($2, abi) == 1 { print $NF; exit }' <<<"$ldcache")
        [ -n "$file" ] || { echo "$lib is not installed: no AppImage" >&2; exit 1; }
        file=$(readlink -f "$file")
        install -D -m 644 "$file" "$appdir/usr/lib/$lib/$lib"
        # (dpkg may know the file under /lib, the link to /usr/lib)
        package=$({ dpkg -S "$file" || dpkg -S "${file#/usr}"; } 2>/dev/null | head -n 1 | cut -d: -f1)
        install -D -m 644 "/usr/share/doc/$package/copyright" "$appdir/usr/share/doc/$package/copyright"
    done
    sed "s/@ABI@/$abi/" > "$appdir/AppRun" <<'EOF'
#!/bin/sh
here=$(dirname "$(readlink -f "$0")")
case "${1:-}" in
    --core)
        shift
        exec "$here/usr/bin/paxon-core" "$@"
        ;;
    --service | --install-service | --uninstall-service | --service-status)
        exec "$here/usr/bin/paxon-core" "$@"
        ;;
esac
# The windowing libraries this system does not have; its own come first, as they fit its
# keyboard tables and display server. libxkbcommon-x11 reaches into libxkbcommon and crashes
# with one of another version: both are the system's, or both are these.
ldcache=$(PATH="$PATH:/usr/sbin:/sbin" ldconfig -p 2>/dev/null)
has() {
    case $ldcache in
        *"$1 (@ABI@"*) ;;
        *) return 1 ;;
    esac
}
for dir in "$here"/usr/lib/*/; do
    dir=${dir%/}
    case ${dir##*/} in
        libxkbcommon*) has libxkbcommon.so.0 && has libxkbcommon-x11.so.0 ;;
        *) has "${dir##*/}" ;;
    esac || LD_LIBRARY_PATH=${LD_LIBRARY_PATH:+$LD_LIBRARY_PATH:}$dir
done
[ -z "${LD_LIBRARY_PATH:-}" ] || export LD_LIBRARY_PATH
exec "$here/usr/bin/paxon" "$@"
EOF
    chmod 755 "$appdir/AppRun"
    ARCH=$arch "$tool" ${APPIMAGE_RUNTIME:+--runtime-file "$APPIMAGE_RUNTIME"} "$appdir" "$out/Paxon-$PAXON_RELEASE-$arch.AppImage"
    echo "AppImage: $out/Paxon-$PAXON_RELEASE-$arch.AppImage"
fi

# nfpm-core.yaml and nfpm.yaml with the architecture of this machine (nfpm takes Go's names:
# amd64, arm64), copied to out/stage/linux
nfpm_config() { # <package>
    local file=nfpm.yaml
    [ "$1" = paxon-core ] && file=nfpm-core.yaml
    command -v nfpm >/dev/null 2>&1 || { echo "nfpm not in PATH: no Arch or rpm package" >&2; exit 1; }
    sed "s/^arch: .*/arch: $debarch/" "$here/$file" > "$stages/$file"
    grep -q "^arch: $debarch\$" "$stages/$file"
    echo "$stages/$file"
}

if [ $rpm = 1 ]; then
    for package in paxon-core paxon; do
        config=$(nfpm_config $package)
        pkgfile="$out/$package-$PAXON_RELEASE-1.$arch.rpm"
        rm -f "$pkgfile"
        (cd "$root" && PAXON_RELEASE=$PAXON_RELEASE nfpm package -f "$config" -p rpm -t "$pkgfile")
        echo "rpm package: $pkgfile"
    done
fi

if [ $archpkg = 1 ]; then
    command -v bsdtar >/dev/null 2>&1 || { echo "bsdtar not in PATH: no Arch package" >&2; exit 1; }
    for package in paxon-core paxon; do
        config=$(nfpm_config $package)
        pkgfile="$out/$package-$PAXON_RELEASE-1-$arch.pkg.tar.zst"
        nfpm_pkg="$stages/$package.nfpm.pkg.tar.zst"
        rm -f "$pkgfile" "$nfpm_pkg"
        (cd "$root" && PAXON_RELEASE=$PAXON_RELEASE nfpm package -f "$config" -p archlinux -t "$nfpm_pkg")
        # nfpm gives the directories Go's directory bit in their mode (0o20000000755), so pacman
        # warns "directory permissions differ" on each. The package is made again as makepkg
        # makes it: from the same tree with nfpm's .PKGINFO (and .INSTALL), owned by root.
        tree="$pkgs/$package"
        rm -f "$tree/.PKGINFO" "$tree/.INSTALL" "$tree/.MTREE"
        bsdtar -xf "$nfpm_pkg" -C "$tree" .PKGINFO
        meta=(.PKGINFO)
        if bsdtar -tf "$nfpm_pkg" | grep -qx .INSTALL; then
            bsdtar -xf "$nfpm_pkg" -C "$tree" .INSTALL
            meta+=(.INSTALL)
        fi
        owner=(--uid 0 --gid 0 --uname root --gname root)
        (cd "$tree" &&
            LANG=C bsdtar -czf .MTREE --format=mtree "${owner[@]}" \
                --options='!all,use-set,type,uid,gid,mode,time,size,md5,sha256,link' "${meta[@]}" usr &&
            LANG=C bsdtar -cf - "${owner[@]}" .MTREE "${meta[@]}" usr | zstd -q -c -T0 -19 > "$pkgfile")
        rm -f "$tree/.PKGINFO" "$tree/.INSTALL" "$tree/.MTREE"
        echo "Arch package: $pkgfile"
    done
fi
