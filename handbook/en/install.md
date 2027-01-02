The current packages are on the [download page](https://paxon.app/en/download.html).

## Packages {#which}

The file names contain the version, here `4.0.4057`.

| System | Package |
|---|---|
| Debian from 12, Ubuntu from 22.04, Linux Mint from 21 | `paxon` and `paxon-core` as `.deb` for `amd64` |
| Raspberry Pi OS, 64 bit | both `.deb` for `arm64`, from »bookworm« |
| Raspberry Pi OS, 32 bit | both `.deb` for `armhf`, from »bookworm« |
| Fedora, openSUSE | both `.rpm` |
| Arch Linux | both `.pkg.tar.zst` |
| other Linux distributions | `.AppImage` or `.tar.gz`, from glibc 2.35 |
| macOS from 11 | `.dmg`, for Apple silicon and Intel |
| Windows 10 and 11 | `Paxon-4.0.4057-windows-x64-setup.exe` |
| Windows 7 SP1 and 32-bit Windows | `Paxon-4.0.4057-windows7-x86-setup.exe` |

`dpkg --print-architecture` names the architecture of a Raspberry Pi.

## Linux, distribution packages {#linux}

`paxon` requires `paxon-core` in the same version; install both together.

Debian, Ubuntu, Linux Mint and Raspberry Pi OS:

```
sudo apt install ./paxon-core_*.deb ./paxon_*.deb
```

Fedora:

```
sudo dnf install ./paxon-*.rpm
```

Arch Linux:

```
sudo pacman -U paxon-*.pkg.tar.zst
```

Sound goes through ALSA. The file dialogs need xdg-desktop-portal or zenity, updates from the window `pkexec` (polkit).

For serial ports your user must be in the group `dialout` (Arch Linux: `uucp`). The change takes effect at the next login:

```
sudo usermod -aG dialout $USER
```

## Linux, AppImage {#appimage}

Make the file executable with `chmod +x Paxon-*.AppImage` and start it. The menu entry is created at the first start; if the file is
moved, Paxon adjusts it at the next start. It is in `~/.local/share/applications/paxon.desktop`, the icon in `~/.local/share/icons/hicolor`.
If Paxon is installed as a package or there is a `paxon.desktop` of your own already, Paxon writes nothing.

## macOS {#macos}

Drag Paxon from the `.dmg` into the folder »Applications«, or install it with Homebrew:

```
brew install --cask udvlp/tap/paxon
```

The soundmodem needs access to the microphone; macOS asks for it at the first use.

## Windows {#windows}

The installer is signed, publisher »Open Source Developer Ulf Haueisen«. An existing Paxon 3 is left untouched.

The `.zip` runs without installation: unpack it into a folder of its own and start `paxon.exe`. All files of the package must stay
in the same folder.

## Updates {#updates}

Paxon can look for new versions and install them itself, see [Updates](page:updates).
