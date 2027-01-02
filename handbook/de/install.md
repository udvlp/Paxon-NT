Die aktuellen Pakete stehen auf der [Download-Seite](https://paxon.app/download.html).

## Pakete {#which}

Im Dateinamen steht die Version, hier `4.0.4057`.

| System | Paket |
|---|---|
| Debian ab 12, Ubuntu ab 22.04, Linux Mint ab 21 | `paxon` und `paxon-core` als `.deb` für `amd64` |
| Raspberry Pi OS, 64 Bit | beide `.deb` für `arm64`, ab »bookworm« |
| Raspberry Pi OS, 32 Bit | beide `.deb` für `armhf`, ab »bookworm« |
| Fedora, openSUSE | beide `.rpm` |
| Arch Linux | beide `.pkg.tar.zst` |
| andere Linux-Distributionen | `.AppImage` oder `.tar.gz`, ab glibc 2.35 |
| macOS ab 11 | `.dmg`, für Apple Silicon und Intel |
| Windows 10 und 11 | `Paxon-4.0.4057-windows-x64-setup.exe` |
| Windows 7 SP1 und 32-Bit-Windows | `Paxon-4.0.4057-windows7-x86-setup.exe` |

Die Architektur eines Raspberry Pi nennt `dpkg --print-architecture`.

## Linux, Pakete der Distribution {#linux}

`paxon` setzt `paxon-core` in derselben Version voraus; installiere beide zusammen.

Debian, Ubuntu, Linux Mint und Raspberry Pi OS:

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

Der Ton läuft über ALSA. Die Dateidialoge benötigen xdg-desktop-portal oder zenity, Aktualisierungen aus dem Fenster `pkexec` (polkit).

Für serielle Schnittstellen muss dein Benutzer in der Gruppe `dialout` sein (Arch Linux: `uucp`). Die Änderung gilt ab der
nächsten Anmeldung:

```
sudo usermod -aG dialout $USER
```

## Linux, AppImage {#appimage}

Mach die Datei mit `chmod +x Paxon-*.AppImage` ausführbar und starte sie. Der Menüeintrag entsteht beim ersten Start; wird die
Datei verschoben, passt Paxon ihn beim nächsten Start an. Er liegt in `~/.local/share/applications/paxon.desktop`, das Symbol in
`~/.local/share/icons/hicolor`. Ist Paxon als Paket installiert oder gibt es dort schon ein eigenes `paxon.desktop`, schreibt Paxon nichts.

## macOS {#macos}

Zieh Paxon aus dem `.dmg` in den Ordner »Programme«, oder installiere mit Homebrew:

```
brew install --cask udvlp/tap/paxon
```

Das Soundmodem braucht den Zugriff auf das Mikrofon, nach dem macOS bei der ersten Benutzung fragt.

## Windows {#windows}

Das Installationsprogramm ist signiert, Herausgeber »Open Source Developer Ulf Haueisen«. Ein vorhandenes Paxon 3 bleibt
unverändert.

Das `.zip` läuft ohne Installation: in einen eigenen Ordner entpacken und `paxon.exe` starten. Alle Dateien des Pakets müssen
im selben Ordner bleiben.

## Aktualisierungen {#updates}

Paxon kann selbst nach neuen Versionen suchen und sie installieren, siehe [Aktualisierungen](page:updates).
