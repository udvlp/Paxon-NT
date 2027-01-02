Los paquetes actuales están en la [página de descarga](https://paxon.app/es/download.html).

## Paquetes {#which}

El nombre del archivo incluye la versión, aquí `4.0.4057`.

| Sistema | Paquete |
|---|---|
| Debian a partir de 12, Ubuntu a partir de 22.04, Linux Mint a partir de 21 | `paxon` y `paxon-core` como `.deb` para `amd64` |
| Raspberry Pi OS, 64 bits | ambos `.deb` para `arm64`, a partir de «bookworm» |
| Raspberry Pi OS, 32 bits | ambos `.deb` para `armhf`, a partir de «bookworm» |
| Fedora, openSUSE | ambos `.rpm` |
| Arch Linux | ambos `.pkg.tar.zst` |
| otras distribuciones de Linux | `.AppImage` o `.tar.gz`, a partir de glibc 2.35 |
| macOS a partir de 11 | `.dmg`, para Apple Silicon e Intel |
| Windows 10 y 11 | `Paxon-4.0.4057-windows-x64-setup.exe` |
| Windows 7 SP1 y Windows de 32 bits | `Paxon-4.0.4057-windows7-x86-setup.exe` |

La arquitectura de una Raspberry Pi la indica `dpkg --print-architecture`.

## Linux, paquetes de la distribución {#linux}

`paxon` requiere `paxon-core` en la misma versión; instala los dos juntos.

Debian, Ubuntu, Linux Mint y Raspberry Pi OS:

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

El sonido va por ALSA. Los diálogos de archivo necesitan xdg-desktop-portal o zenity; las actualizaciones desde la ventana, `pkexec`
(polkit).

Para los puertos serie, tu usuario debe pertenecer al grupo `dialout` (Arch Linux: `uucp`). El cambio vale a partir del siguiente inicio
de sesión:

```
sudo usermod -aG dialout $USER
```

## Linux, AppImage {#appimage}

Haz ejecutable el archivo con `chmod +x Paxon-*.AppImage` e inícialo. La entrada del menú se crea en el primer inicio; si mueves el
archivo, Paxon la adapta en el siguiente. Está en `~/.local/share/applications/paxon.desktop`, y el icono en
`~/.local/share/icons/hicolor`. Si Paxon está instalado como paquete o ya hay allí un `paxon.desktop` propio, Paxon no escribe nada.

## macOS {#macos}

Arrastra Paxon del `.dmg` a la carpeta «Aplicaciones» o instálalo con Homebrew:

```
brew install --cask udvlp/tap/paxon
```

El soundmodem necesita acceso al micrófono; macOS lo pide la primera vez que se usa.

## Windows {#windows}

El instalador está firmado, editor «Open Source Developer Ulf Haueisen». Si ya hay un Paxon 3, no se modifica.

El `.zip` funciona sin instalación: descomprímelo en una carpeta propia e inicia `paxon.exe`. Todos los archivos del paquete deben
permanecer en la misma carpeta.

## Actualizaciones {#updates}

Paxon puede buscar nuevas versiones e instalarlas él mismo, véase [Actualizaciones](page:updates).
