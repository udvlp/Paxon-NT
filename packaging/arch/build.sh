#!/usr/bin/env bash
# Checks the PKGBUILD the way the AUR uses it: builds the package with makepkg, installs it and
# looks at what it installed. Runs as root in a throwaway Arch container, from the repository
# root:
#   docker run --rm -v "$PWD:/src:ro" -w /src archlinux:base-devel bash packaging/arch/build.sh
# The PKGBUILD names a release's source archive on GitHub. By default this checkout stands in
# for that archive, under the version of crates/paxon/src/version.rs, so that the build shows
# what the next release would do; `build.sh release` builds the PKGBUILD as it is, from the
# release it names.
set -euo pipefail

mode=${1:-checkout}
src=$PWD
arch=$src/packaging/arch

pacman -Syu --noconfirm --needed base-devel
useradd -m build
echo 'build ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/build
work=/home/build/paxon
install -d -o build "$work"
install -m644 -o build "$arch/PKGBUILD" "$arch/.SRCINFO" "$work/"
cd "$work"

# The AUR reads the package's data from .SRCINFO, which has to follow the PKGBUILD.
sudo -u build makepkg --printsrcinfo | diff -u .SRCINFO -

if [[ $mode == release ]]; then
    sudo -u build makepkg --syncdeps --noconfirm
else
    . "$src/packaging/version.sh"
    version=$PAXON_RELEASE
    sed -i "s/^pkgver=.*/pkgver=$version/" PKGBUILD
    # The archive of the checkout has no checksum to check; the other sources keep theirs.
    sed -i "s/^sha256sums=('[0-9a-f]*'/sha256sums=('SKIP'/" PKGBUILD
    grep -q "^sha256sums=('SKIP'" PKGBUILD
    tar -C "$src" --exclude=./.git --exclude=./target --exclude=./out \
        --transform "flags=r;s,^\.,Paxon-NT-$version," -czf "paxon-$version.tar.gz" .
    chown build "paxon-$version.tar.gz"
    sudo -u build makepkg --syncdeps --noconfirm
fi

pacman -U --noconfirm paxon-*.pkg.tar.zst
paxon --version
test -f /usr/share/applications/paxon.desktop
test -f /usr/share/icons/hicolor/256x256/apps/paxon.png
test -f /usr/share/paxon/fonts/tahoma.ttf
test -f /usr/share/paxon/fonts/tahomabd.ttf
test -f /usr/share/licenses/paxon/LICENSE.md
# Every library the program links comes with the package's dependencies, and so do those it
# loads at run time.
if ldd /usr/bin/paxon | grep 'not found'; then
    exit 1
fi
for library in libasound.so.2 libX11.so.6 libxkbcommon-x11.so.0 libwayland-client.so.0 \
    libdbus-1.so.3; do
    test -e "/usr/lib/$library"
done
