Paxon @VERSION@, the Rust version of the packet-radio terminal: it looks like Paxon on
Windows 11 and runs on Linux, macOS and Windows. Every package holds the window (`paxon`) and
the core (`paxon-core`), which the window starts or which runs as a service
(`paxon-core --install-service`); on Linux the .deb, .rpm and Arch packages come in two.

## Downloads

### Windows 10/11, 64-bit

| Package | File and installation |
| --- | --- |
| Setup | [`Paxon-@RELEASE@-windows-x64-setup.exe`](@DOWNLOAD@/Paxon-@RELEASE@-windows-x64-setup.exe): installs to `Program Files\Paxon` (administrator rights), next to an installed Delphi version |
| Without installing | [`Paxon-@RELEASE@-windows-x64.zip`](@DOWNLOAD@/Paxon-@RELEASE@-windows-x64.zip): unpack into a folder of its own and start `paxon.exe` |

Setup and the programs, also those in the zip, are signed (Certum, "Open Source Developer Ulf
Haueisen"). SmartScreen may still warn about a new release for a while; choose *More info* ›
*Run anyway*. `paxon-flexnet.exe` is the 32-bit helper for PC/FlexNet's `flxapi32.dll`. The
setup can set up the core as a service (`/SERVICE` when silent).

### Windows 7 SP1 or later, 32-bit

| Package | File and installation |
| --- | --- |
| Setup | [`Paxon-@RELEASE@-windows7-x86-setup.exe`](@DOWNLOAD@/Paxon-@RELEASE@-windows7-x86-setup.exe): installs to `Program Files\Paxon NT` (administrator rights), next to an installed Delphi version |
| Without installing | [`Paxon-@RELEASE@-windows7-x86.zip`](@DOWNLOAD@/Paxon-@RELEASE@-windows7-x86.zip): unpack into a folder of its own and start `paxon.exe` |

The Windows program built for 32-bit Windows 7, with substitutes for the functions Windows 7
lacks (YY-Thunks, VC-LTL5), signed like the x64 packages. Installed with the setup it updates
itself; on Windows 10 and 11 take the x64 packages.

### macOS 11 or later, universal (Apple Silicon and Intel)

| Package | File and installation |
| --- | --- |
| Disk image | [`Paxon-@RELEASE@-macos-universal.dmg`](@DOWNLOAD@/Paxon-@RELEASE@-macos-universal.dmg): drag Paxon into Applications |

The app and the disk image are signed and notarized by Apple; the app opens without a warning.

### Linux x64, 64-bit

| Package | File and installation |
| --- | --- |
| Debian 12, Ubuntu 22.04 or later | [`paxon_@RELEASE@_amd64.deb`](@DOWNLOAD@/paxon_@RELEASE@_amd64.deb) and [`paxon-core_@RELEASE@_amd64.deb`](@DOWNLOAD@/paxon-core_@RELEASE@_amd64.deb): `sudo apt install ./paxon_@RELEASE@_amd64.deb ./paxon-core_@RELEASE@_amd64.deb` |
| Fedora, openSUSE | [`paxon-@RELEASE@-1.x86_64.rpm`](@DOWNLOAD@/paxon-@RELEASE@-1.x86_64.rpm) and [`paxon-core-@RELEASE@-1.x86_64.rpm`](@DOWNLOAD@/paxon-core-@RELEASE@-1.x86_64.rpm): `sudo dnf install ./paxon-@RELEASE@-1.x86_64.rpm ./paxon-core-@RELEASE@-1.x86_64.rpm` or `sudo zypper install --allow-unsigned-rpm ./paxon-@RELEASE@-1.x86_64.rpm ./paxon-core-@RELEASE@-1.x86_64.rpm` |
| Arch Linux, Manjaro | [`paxon-@RELEASE@-1-x86_64.pkg.tar.zst`](@DOWNLOAD@/paxon-@RELEASE@-1-x86_64.pkg.tar.zst) and [`paxon-core-@RELEASE@-1-x86_64.pkg.tar.zst`](@DOWNLOAD@/paxon-core-@RELEASE@-1-x86_64.pkg.tar.zst): `sudo pacman -U ./paxon-@RELEASE@-1-x86_64.pkg.tar.zst ./paxon-core-@RELEASE@-1-x86_64.pkg.tar.zst` |
| AppImage, any distribution with glibc 2.35 or later | [`Paxon-@RELEASE@-x86_64.AppImage`](@DOWNLOAD@/Paxon-@RELEASE@-x86_64.AppImage): make it executable and start it |
| Archive, glibc 2.35 or later | [`Paxon-@RELEASE@-linux-x86_64.tar.gz`](@DOWNLOAD@/Paxon-@RELEASE@-linux-x86_64.tar.gz): unpack and start `paxon`; `./install.sh` adds a menu entry |

### Linux i386/i686, 32-bit

| Package | File and installation |
| --- | --- |
| Debian 12 or later | [`paxon_@RELEASE@_i386.deb`](@DOWNLOAD@/paxon_@RELEASE@_i386.deb) and [`paxon-core_@RELEASE@_i386.deb`](@DOWNLOAD@/paxon-core_@RELEASE@_i386.deb): `sudo apt install ./paxon_@RELEASE@_i386.deb ./paxon-core_@RELEASE@_i386.deb` |
| Archive, glibc 2.35 or later | [`Paxon-@RELEASE@-linux-i686.tar.gz`](@DOWNLOAD@/Paxon-@RELEASE@-linux-i686.tar.gz): unpack and start `paxon`; `./install.sh` adds a menu entry |

### Linux arm64

| Package | File and installation |
| --- | --- |
| Debian 12, Ubuntu 22.04, Raspberry Pi OS 64-bit bookworm or later | [`paxon_@RELEASE@_arm64.deb`](@DOWNLOAD@/paxon_@RELEASE@_arm64.deb) and [`paxon-core_@RELEASE@_arm64.deb`](@DOWNLOAD@/paxon-core_@RELEASE@_arm64.deb): `sudo apt install ./paxon_@RELEASE@_arm64.deb ./paxon-core_@RELEASE@_arm64.deb` |
| Fedora, openSUSE | [`paxon-@RELEASE@-1.aarch64.rpm`](@DOWNLOAD@/paxon-@RELEASE@-1.aarch64.rpm) and [`paxon-core-@RELEASE@-1.aarch64.rpm`](@DOWNLOAD@/paxon-core-@RELEASE@-1.aarch64.rpm): `sudo dnf install ./paxon-@RELEASE@-1.aarch64.rpm ./paxon-core-@RELEASE@-1.aarch64.rpm` or `sudo zypper install --allow-unsigned-rpm ./paxon-@RELEASE@-1.aarch64.rpm ./paxon-core-@RELEASE@-1.aarch64.rpm` |
| Arch Linux ARM, Manjaro ARM | [`paxon-@RELEASE@-1-aarch64.pkg.tar.zst`](@DOWNLOAD@/paxon-@RELEASE@-1-aarch64.pkg.tar.zst) and [`paxon-core-@RELEASE@-1-aarch64.pkg.tar.zst`](@DOWNLOAD@/paxon-core-@RELEASE@-1-aarch64.pkg.tar.zst): `sudo pacman -U ./paxon-@RELEASE@-1-aarch64.pkg.tar.zst ./paxon-core-@RELEASE@-1-aarch64.pkg.tar.zst` |
| AppImage, any distribution with glibc 2.35 or later | [`Paxon-@RELEASE@-aarch64.AppImage`](@DOWNLOAD@/Paxon-@RELEASE@-aarch64.AppImage): make it executable and start it |
| Archive, glibc 2.35 or later | [`Paxon-@RELEASE@-linux-aarch64.tar.gz`](@DOWNLOAD@/Paxon-@RELEASE@-linux-aarch64.tar.gz): unpack and start `paxon`; `./install.sh` adds a menu entry |

### Linux armhf/armv7, 32-bit (Raspberry Pi OS 32-bit on Pi 2 to 5)

For Debian 13 (trixie), Raspberry Pi OS trixie and later: built for their ALSA library with
64-bit `time_t` (`libasound2t64`); not for Debian 12 / Raspberry Pi OS bookworm.

| Package | File and installation |
| --- | --- |
| Debian, Raspberry Pi OS 32-bit | [`paxon_@RELEASE@_armhf.deb`](@DOWNLOAD@/paxon_@RELEASE@_armhf.deb) and [`paxon-core_@RELEASE@_armhf.deb`](@DOWNLOAD@/paxon-core_@RELEASE@_armhf.deb): `sudo apt install ./paxon_@RELEASE@_armhf.deb ./paxon-core_@RELEASE@_armhf.deb` |
| Archive, glibc 2.39 or later | [`Paxon-@RELEASE@-linux-armv7.tar.gz`](@DOWNLOAD@/Paxon-@RELEASE@-linux-armv7.tar.gz): unpack and start `paxon`; `./install.sh` adds a menu entry |

### Notes for Linux

- Dialogs and menus use the built-in Selawik, Microsoft's open stand-in for Segoe UI. Sound
  needs ALSA (`libasound2`, `alsa-lib`), the file dialogs xdg-desktop-portal or zenity. For a
  serial TNC your user has to be in the group `dialout` (Debian, Ubuntu, Fedora, openSUSE) or
  `uucp` (Arch, Manjaro); log in again after `sudo usermod -aG <group> $USER`. On Arch the
  optional packages are `xdg-desktop-portal` or `zenity`, `xdg-utils` and `gnupg` (PGP).
- Without a desktop (a Raspberry Pi at the radio, a server) the package `paxon-core` alone is
  enough: it needs only glibc, libgcc and ALSA. `sudo paxon-core --install-service` makes it a
  system service (account `paxon`, data in `/var/lib/paxon`), `paxon-core --install-service
  --user` a service of your user. The packages never switch the service on; an update restarts
  a running one. With the AppImage: `./Paxon-@RELEASE@-x86_64.AppImage --core --install-service --user`.

### All systems

[`SHA256SUMS.txt`](@DOWNLOAD@/SHA256SUMS.txt) lists the checksums of all files. Each file carries
a build provenance attestation of GitHub: `gh attestation verify <file> --repo udvlp/Paxon-NT`
shows that it was built by the release workflow from this tag. At the first
start the settings of the Delphi version are taken over from the Windows registry where present.
