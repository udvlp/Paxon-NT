Paxon @VERSION@, the Rust version of the packet-radio terminal: it looks like Paxon on
Windows 11 and runs on Windows, macOS and Linux.
<!-- if unsigned -->

**Pre-release:** some packages of this release are not signed yet (see the notes for each
system below). They are built by GitHub Actions from the tagged source, and `SHA256SUMS.txt`
lists their checksums.
<!-- end unsigned -->

## Downloads

| System | File |
| --- | --- |
| Windows 10/11 (x64) | `Paxon-*-windows-x64-setup.exe`: installs to `Program Files\Paxon` (administrator rights), next to an installed Delphi version |
| Windows 10/11 (x64), without installing | `Paxon-*-windows-x64.zip`: unpack into a folder of its own and start `paxon.exe` |
| macOS 11 or later (Apple Silicon and Intel) | `Paxon-*-macos-universal.dmg`: drag Paxon into Applications; `Paxon-*-macos-universal.zip` holds the same app |
| Debian, Ubuntu (x64) | `paxon_*_amd64.deb`: `sudo apt install ./paxon_*_amd64.deb` |
| Arch Linux, Manjaro (x64) | `paxon-*-x86_64.pkg.tar.zst`: `sudo pacman -U ./paxon-*-x86_64.pkg.tar.zst` |
| Linux (x64), Flatpak | `Paxon-*-x86_64.flatpak`: `flatpak install --user ./Paxon-*-x86_64.flatpak` (takes the runtime from Flathub) |
| Linux (x64), Snap | `Paxon-*-x86_64.snap`: `sudo snap install --dangerous ./Paxon-*-x86_64.snap` (not from the Snap Store) |
| Linux (x64), any distribution | `Paxon-*-x86_64.AppImage`: make it executable and start it |
| Linux (x64, glibc 2.35 or later) | `Paxon-*-linux-x86_64.tar.gz`: unpack and start `paxon`; `./install.sh` adds a menu entry |

`SHA256SUMS.txt` lists the checksums of all files.

Notes for each system:

<!-- if windows-signed -->
- **Windows:** Setup and the programs, also those in the zip, are signed (Certum, "Open Source
  Developer Ulf Haueisen"). SmartScreen may still warn about a new release for a while; choose
  *More info* › *Run anyway*. `paxon-flexnet.exe` is the 32-bit helper for PC/FlexNet's
  `flxapi32.dll`.
<!-- end windows-signed -->
<!-- if windows-unsigned -->
- **Windows:** Setup and the programs are not signed in this release. SmartScreen warns about
  them; choose *More info* › *Run anyway*. `paxon-flexnet.exe` is the 32-bit helper for
  PC/FlexNet's `flxapi32.dll`.
<!-- end windows-unsigned -->
<!-- if macos-signed -->
- **macOS:** the app and the disk image are signed and notarized by Apple; the app opens without
  a warning.
<!-- end macos-signed -->
<!-- if macos-unsigned -->
- **macOS:** the app is not signed by a developer or notarized in this release, so macOS refuses
  to open it at first. After the first attempt, choose *Open Anyway* under System Settings ›
  Privacy & Security (on macOS 14 and earlier also: right-click Paxon › *Open*). Or, in
  Terminal: `xattr -dr com.apple.quarantine /Applications/Paxon.app`.
<!-- end macos-unsigned -->
- **Linux:** the packages bring Wine's Tahoma (LGPL) for systems without Tahoma. Sound needs
  ALSA (`libasound2`, `alsa-lib`), the file dialogs xdg-desktop-portal or zenity. For a serial
  TNC your user has to be in the group `dialout` (Debian, Ubuntu) or `uucp` (Arch, Manjaro);
  log in again after `sudo usermod -aG <group> $USER`. On Arch the optional packages are
  `xdg-desktop-portal` or `zenity`, `xdg-utils`, `gnupg` (PGP) and `cups` (printing).
- **Flatpak:** the sandbox may use the network (AXUDP), the serial ports, sound and your home
  folder. It keeps its settings apart from an installed package, in
  `~/.var/app/app.paxon.Paxon/config/paxon`. Printing is not available in the Flatpak (its
  runtime has no `lp`).
- **Snap:** the network, sound and your home folder (without hidden files) are connected on
  install; printing works where the `cups` interface is connected (`snap connections paxon`
  shows it). A USB serial adapter (`/dev/ttyUSB*`, `/dev/ttyACM*`) needs
  `sudo snap connect paxon:raw-usb`; built-in serial ports (`/dev/ttyS*`) cannot be reached from
  the snap, so use another package for them. Settings and the PGP keyring are kept in
  `~/snap/paxon`.

At the first start the settings of the Delphi version are taken over from the Windows registry
where present.
