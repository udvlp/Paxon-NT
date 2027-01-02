De actuele pakketten staan op de [downloadpagina](https://paxon.app/nl/download.html).

## Pakketten {#which}

In de bestandsnaam staat de versie, hier `4.0.4057`.

| Systeem | Pakket |
|---|---|
| Debian vanaf 12, Ubuntu vanaf 22.04, Linux Mint vanaf 21 | `paxon` en `paxon-core` als `.deb` voor `amd64` |
| Raspberry Pi OS, 64 bit | beide `.deb` voor `arm64`, vanaf «bookworm» |
| Raspberry Pi OS, 32 bit | beide `.deb` voor `armhf`, vanaf «bookworm» |
| Fedora, openSUSE | beide `.rpm` |
| Arch Linux | beide `.pkg.tar.zst` |
| andere Linux-distributies | `.AppImage` of `.tar.gz`, vanaf glibc 2.35 |
| macOS vanaf 11 | `.dmg`, voor Apple Silicon en Intel |
| Windows 10 en 11 | `Paxon-4.0.4057-windows-x64-setup.exe` |
| Windows 7 SP1 en 32 bits Windows | `Paxon-4.0.4057-windows7-x86-setup.exe` |

De architectuur van een Raspberry Pi vraag je op met `dpkg --print-architecture`.

## Linux, pakketten van de distributie {#linux}

`paxon` vereist `paxon-core` in dezelfde versie; installeer beide samen.

Debian, Ubuntu, Linux Mint en Raspberry Pi OS:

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

Het geluid loopt via ALSA. De bestandsdialogen hebben xdg-desktop-portal of zenity nodig, updates vanuit het venster `pkexec`
(polkit).

Voor seriële poorten moet je gebruiker lid zijn van de groep `dialout` (Arch Linux: `uucp`). De wijziging geldt vanaf de volgende
aanmelding:

```
sudo usermod -aG dialout $USER
```

## Linux, AppImage {#appimage}

Maak het bestand uitvoerbaar met `chmod +x Paxon-*.AppImage` en start het. Het menu-item ontstaat bij de eerste start; wordt het
bestand verplaatst, dan past Paxon het bij de volgende start aan. Het staat in `~/.local/share/applications/paxon.desktop`, het
pictogram in `~/.local/share/icons/hicolor`. Is Paxon als pakket geïnstalleerd of staat daar al een eigen `paxon.desktop`, dan
schrijft Paxon niets.

## macOS {#macos}

Sleep Paxon uit de `.dmg` naar de map «Programma’s», of installeer met Homebrew:

```
brew install --cask udvlp/tap/paxon
```

De soundmodem heeft toegang tot de microfoon nodig; macOS vraagt daar bij het eerste gebruik om.

## Windows {#windows}

Het installatieprogramma is ondertekend, uitgever «Open Source Developer Ulf Haueisen». Een aanwezige Paxon 3 blijft ongewijzigd.

De `.zip` werkt zonder installatie: pak hem uit in een eigen map en start `paxon.exe`. Alle bestanden van het pakket moeten in
dezelfde map blijven.

## Updates {#updates}

Paxon kan zelf naar nieuwe versies zoeken en ze installeren, zie [Updates](page:updates).
