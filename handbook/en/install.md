Paxon is free and installed in a few minutes. Get the package for your computer from the
[download page](https://paxon.app/en/download.html), then follow the section for your system.

## Which package? {#which}

In the names `4.0.4056` is the version; always take the newest.

| Computer | Package |
|---|---|
| Windows 10 or 11 | `Paxon-4.0.4056-windows-x64-setup.exe` |
| Windows 7 with SP1, or Windows with 32 bits | `Paxon-4.0.4056-windows7-x86-setup.exe` |
| Mac with macOS 11 or newer | the file ending in `.dmg`, the same for Apple and Intel processors |
| Debian, Ubuntu, Linux Mint | the two `.deb` packages for `amd64` |
| Raspberry Pi with a 64-bit system | the two `.deb` packages for `arm64` |
| Raspberry Pi with a 32-bit system | the two `.deb` packages for `armhf`, from Raspberry Pi OS “trixie” |
| Fedora, openSUSE | the two `.rpm` packages |
| Arch Linux | the two `.pkg.tar.zst` packages |
| other Linux, without installing | the file ending in `.AppImage` |

Whether a Raspberry Pi runs with 32 or 64 bits is told by the command `dpkg --print-architecture` in a terminal.

## Windows {#windows}

1. Start the downloaded file with a double click.
2. Allow Windows to install it when it asks. The publisher shown is “Open Source Developer Ulf Haueisen”.
3. Follow the installer to its end.

Paxon is then in the Start menu. An existing Paxon 3 is left alone, you can use both side by side.

If you do not want to install anything, take the package ending in `.zip`: unpack it into a folder of its own and start
`paxon.exe` there. Keep all files together, Paxon needs them.

## macOS {#macos}

1. Open the file ending in `.dmg`.
2. Drag Paxon into the folder “Applications”.
3. Start Paxon from there.

With Homebrew it is a single step:

```
brew install --cask udvlp/tap/paxon
```

When Paxon uses the sound card for the first time, macOS asks whether it may access the microphone. Allow it, or Paxon
hears nothing.

## Linux with packages {#linux}

There are always two packages, and Paxon needs both in the same version. Put them into one folder, open a terminal there
and enter the command for your system.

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

Paxon is then in the menu of your desktop. For a TNC on a serial port your user must be allowed to open it. On Debian
and its relatives this command does it; log out and in again afterwards:

```
sudo adduser $USER dialout
```

## Linux without installing {#appimage}

1. Download the file ending in `.AppImage` into a folder where it can stay.
2. Make it executable in its properties, or in a terminal with `chmod +x Paxon-*.AppImage`.
3. Start it with a double click.

Paxon makes its menu entry itself. If you move the file, the entry follows at the next start.

## New versions {#updates}

You need not look after new versions: at its first start Paxon asks whether it may look for them. More about that is
under [New versions](page:updates).

Now [start Paxon for the first time](page:first-start).
