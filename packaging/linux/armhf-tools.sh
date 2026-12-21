#!/usr/bin/env bash
# Sets up an x64 Ubuntu (24.04, GitHub's runner) to cross-build for armhf
# (armv7-unknown-linux-gnueabihf, release.yml and ci.yml): the cross gcc and binutils, the
# armhf ALSA library and headers from Ubuntu's ports archive (the main archive has no armhf),
# dpkg-dev for dpkg-shlibdeps. With `qemu`: qemu-user and binfmt as well, to run armhf
# programs.
#
#   packaging/linux/armhf-tools.sh [qemu]
set -euo pipefail

. /etc/os-release
sudo dpkg --add-architecture armhf
# the main archive's sources for the machine's own architectures only
if [ -f /etc/apt/sources.list.d/ubuntu.sources ] &&
    ! grep -q '^Architectures:' /etc/apt/sources.list.d/ubuntu.sources; then
    sudo sed -i '/^Types: deb/a Architectures: amd64 i386' /etc/apt/sources.list.d/ubuntu.sources
fi
if [ -f /etc/apt/sources.list ]; then
    sudo sed -i -E 's/^deb (https?:)/deb [arch=amd64,i386] \1/' /etc/apt/sources.list
fi
ports=http://ports.ubuntu.com/ubuntu-ports
{
    for suite in "$VERSION_CODENAME" "$VERSION_CODENAME-updates" "$VERSION_CODENAME-security"; do
        echo "deb [arch=armhf] $ports $suite main universe"
    done
} | sudo tee /etc/apt/sources.list.d/armhf-ports.list > /dev/null
sudo apt-get update
packages=(gcc-arm-linux-gnueabihf libc6-dev-armhf-cross libasound2-dev:armhf dpkg-dev)
[ "${1:-}" = qemu ] && packages+=(qemu-user-static binfmt-support)
sudo apt-get install -y --no-install-recommends "${packages[@]}"

# Every cargo command afterwards builds with the cross gcc and the armhf libraries.
if [ -n "${GITHUB_ENV:-}" ]; then
    {
        echo "CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER=arm-linux-gnueabihf-gcc"
        echo "CC_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-gcc"
        echo "PKG_CONFIG_ALLOW_CROSS=1"
        echo "PKG_CONFIG_LIBDIR=/usr/lib/arm-linux-gnueabihf/pkgconfig:/usr/share/pkgconfig"
    } >> "$GITHUB_ENV"
fi
