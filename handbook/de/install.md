Paxon ist kostenlos und in wenigen Minuten installiert. Lade das Paket für deinen Rechner von der
[Download-Seite](https://paxon.app/download.html) und folge dann dem Abschnitt für dein System.

## Welches Paket? {#which}

In den Namen steht `4.0.4056` für die Version; nimm immer die neueste.

| Rechner | Paket |
|---|---|
| Windows 10 oder 11 | `Paxon-4.0.4056-windows-x64-setup.exe` |
| Windows 7 mit SP1 oder Windows mit 32 Bit | `Paxon-4.0.4056-windows7-x86-setup.exe` |
| Mac mit macOS 11 oder neuer | die Datei mit der Endung `.dmg`, für Apple- und Intel-Prozessoren dieselbe |
| Debian, Ubuntu, Linux Mint | die beiden Pakete `.deb` für `amd64` |
| Raspberry Pi mit 64-Bit-System | die beiden Pakete `.deb` für `arm64` |
| Raspberry Pi mit 32-Bit-System | die beiden Pakete `.deb` für `armhf`, ab Raspberry Pi OS „trixie“ |
| Fedora, openSUSE | die beiden Pakete `.rpm` |
| Arch Linux | die beiden Pakete `.pkg.tar.zst` |
| anderes Linux, ohne Installation | die Datei mit der Endung `.AppImage` |

Ob ein Raspberry Pi mit 32 oder 64 Bit läuft, sagt im Terminal der Befehl `dpkg --print-architecture`.

## Windows {#windows}

1. Starte die geladene Datei mit einem Doppelklick.
2. Erlaube Windows die Installation, wenn es fragt. Als Herausgeber steht dort „Open Source Developer Ulf Haueisen“.
3. Folge dem Installationsprogramm bis zum Ende.

Paxon steht danach im Startmenü. Ein vorhandenes Paxon 3 bleibt unberührt, beide lassen sich nebeneinander benutzen.

Willst du nichts installieren, nimm das Paket mit der Endung `.zip`: Entpacke es in einen eigenen Ordner und starte dort
`paxon.exe`. Lass alle Dateien beisammen, Paxon braucht sie.

## macOS {#macos}

1. Öffne die Datei mit der Endung `.dmg`.
2. Zieh Paxon in den Ordner „Programme“.
3. Starte Paxon von dort.

Mit Homebrew geht es in einem Schritt:

```
brew install --cask udvlp/tap/paxon
```

Beim ersten Benutzen der Soundkarte fragt macOS, ob Paxon auf das Mikrofon zugreifen darf. Erlaube es, sonst hört Paxon
nichts.

## Linux mit Paketen {#linux}

Es sind immer zwei Pakete, und Paxon braucht beide in derselben Version. Leg sie in einen Ordner, öffne dort ein
Terminal und gib den Befehl für dein System ein.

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

Paxon steht danach im Menü deiner Oberfläche. Für einen TNC an einer seriellen Schnittstelle muss dein Benutzer sie
öffnen dürfen. Das erlaubt unter Debian und seinen Verwandten dieser Befehl; melde dich danach ab und wieder an:

```
sudo adduser $USER dialout
```

## Linux ohne Installation {#appimage}

1. Lade die Datei mit der Endung `.AppImage` in einen Ordner, in dem sie bleiben kann.
2. Mach sie in ihren Eigenschaften ausführbar, oder im Terminal mit `chmod +x Paxon-*.AppImage`.
3. Starte sie mit einem Doppelklick.

Den Menüeintrag legt Paxon dabei selbst an. Verschiebst du die Datei, zieht er beim nächsten Start mit.

## Neue Versionen {#updates}

Um neue Versionen musst du dich nicht kümmern: Paxon fragt beim ersten Start, ob es danach suchen darf. Mehr dazu
steht unter [Neue Versionen](page:updates).

Jetzt [starte Paxon zum ersten Mal](page:first-start).
