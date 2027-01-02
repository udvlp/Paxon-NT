Les paquets actuels se trouvent sur la [page de téléchargement](https://paxon.app/fr/download.html).

## Paquets {#which}

Le nom du fichier contient la version, ici `4.0.4057`.

| Système | Paquet |
|---|---|
| Debian à partir de 12, Ubuntu à partir de 22.04, Linux Mint à partir de 21 | `paxon` et `paxon-core` en `.deb` pour `amd64` |
| Raspberry Pi OS, 64 bits | les deux `.deb` pour `arm64`, à partir de « bookworm » |
| Raspberry Pi OS, 32 bits | les deux `.deb` pour `armhf`, à partir de « bookworm » |
| Fedora, openSUSE | les deux `.rpm` |
| Arch Linux | les deux `.pkg.tar.zst` |
| autres distributions Linux | `.AppImage` ou `.tar.gz`, à partir de glibc 2.35 |
| macOS à partir de 11 | `.dmg`, pour Apple Silicon et Intel |
| Windows 10 et 11 | `Paxon-4.0.4057-windows-x64-setup.exe` |
| Windows 7 SP1 et Windows 32 bits | `Paxon-4.0.4057-windows7-x86-setup.exe` |

`dpkg --print-architecture` donne l’architecture d’un Raspberry Pi.

## Linux, paquets de la distribution {#linux}

`paxon` exige `paxon-core` dans la même version ; installez les deux ensemble.

Debian, Ubuntu, Linux Mint et Raspberry Pi OS :

```
sudo apt install ./paxon-core_*.deb ./paxon_*.deb
```

Fedora :

```
sudo dnf install ./paxon-*.rpm
```

Arch Linux :

```
sudo pacman -U paxon-*.pkg.tar.zst
```

Le son passe par ALSA. Les dialogues de fichiers ont besoin de xdg-desktop-portal ou de zenity, les mises à jour depuis la fenêtre de
`pkexec` (polkit).

Pour les ports série, votre utilisateur doit appartenir au groupe `dialout` (Arch Linux : `uucp`). La modification prend effet à
l’ouverture de session suivante :

```
sudo usermod -aG dialout $USER
```

## Linux, AppImage {#appimage}

Rendez le fichier exécutable avec `chmod +x Paxon-*.AppImage` et lancez-le. L’entrée de menu est créée au premier démarrage ; si le
fichier est déplacé, Paxon l’adapte au démarrage suivant. Elle se trouve dans `~/.local/share/applications/paxon.desktop`, l’icône dans
`~/.local/share/icons/hicolor`. Si Paxon est installé comme paquet ou si un `paxon.desktop` personnel existe déjà à cet endroit, Paxon
n’écrit rien.

## macOS {#macos}

Faites glisser Paxon du `.dmg` vers le dossier « Applications », ou installez-le avec Homebrew :

```
brew install --cask udvlp/tap/paxon
```

Le soundmodem a besoin de l’accès au microphone, que macOS demande à la première utilisation.

## Windows {#windows}

Le programme d’installation est signé, éditeur « Open Source Developer Ulf Haueisen ». Un Paxon 3 déjà présent reste inchangé.

Le `.zip` fonctionne sans installation : décompressez-le dans un dossier à part et lancez `paxon.exe`. Tous les fichiers du paquet doivent
rester dans le même dossier.

## Mises à jour {#updates}

Paxon peut rechercher lui-même les nouvelles versions et les installer, voir [Mises à jour](page:updates).
