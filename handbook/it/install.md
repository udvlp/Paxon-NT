I pacchetti attuali sono nella [pagina di download](https://paxon.app/it/download.html).

## Pacchetti {#which}

Il nome del file contiene la versione, qui `4.0.4057`.

| Sistema | Pacchetto |
|---|---|
| Debian da 12, Ubuntu da 22.04, Linux Mint da 21 | `paxon` e `paxon-core` come `.deb` per `amd64` |
| Raspberry Pi OS, 64 bit | entrambi i `.deb` per `arm64`, da «bookworm» |
| Raspberry Pi OS, 32 bit | entrambi i `.deb` per `armhf`, da «bookworm» |
| Fedora, openSUSE | entrambi i `.rpm` |
| Arch Linux | entrambi i `.pkg.tar.zst` |
| altre distribuzioni Linux | `.AppImage` o `.tar.gz`, da glibc 2.35 |
| macOS da 11 | `.dmg`, per Apple Silicon e Intel |
| Windows 10 e 11 | `Paxon-4.0.4057-windows-x64-setup.exe` |
| Windows 7 SP1 e Windows a 32 bit | `Paxon-4.0.4057-windows7-x86-setup.exe` |

L’architettura di un Raspberry Pi è indicata da `dpkg --print-architecture`.

## Linux, pacchetti della distribuzione {#linux}

`paxon` richiede `paxon-core` nella stessa versione; installali insieme.

Debian, Ubuntu, Linux Mint e Raspberry Pi OS:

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

L’audio passa per ALSA. Le finestre di selezione dei file richiedono xdg-desktop-portal o zenity, gli aggiornamenti dalla finestra `pkexec`
(polkit).

Per le porte seriali il tuo utente deve appartenere al gruppo `dialout` (Arch Linux: `uucp`). La modifica vale dal prossimo accesso:

```
sudo usermod -aG dialout $USER
```

## Linux, AppImage {#appimage}

Rendi il file eseguibile con `chmod +x Paxon-*.AppImage` e avvialo. La voce di menu viene creata al primo avvio; se sposti il file, Paxon la
adatta all’avvio successivo. Si trova in `~/.local/share/applications/paxon.desktop`, l’icona in `~/.local/share/icons/hicolor`. Se Paxon è
installato come pacchetto o se lì esiste già un tuo `paxon.desktop`, Paxon non scrive nulla.

## macOS {#macos}

Trascina Paxon dal `.dmg` nella cartella «Applicazioni», oppure installalo con Homebrew:

```
brew install --cask udvlp/tap/paxon
```

Il soundmodem richiede l’accesso al microfono, che macOS chiede al primo utilizzo.

## Windows {#windows}

Il programma di installazione è firmato, autore «Open Source Developer Ulf Haueisen». Un Paxon 3 già presente resta invariato.

Il `.zip` funziona senza installazione: estrailo in una cartella propria e avvia `paxon.exe`. Tutti i file del pacchetto devono restare nella
stessa cartella.

## Aggiornamenti {#updates}

Paxon può cercare da sé le nuove versioni e installarle, vedi [Aggiornamenti](page:updates).
