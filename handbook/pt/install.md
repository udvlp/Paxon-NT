Os pacotes atuais estão na [página de transferência](https://paxon.app/pt/download.html).

## Pacotes {#which}

O nome do ficheiro contém a versão, aqui `4.0.4057`.

| Sistema | Pacote |
|---|---|
| Debian a partir de 12, Ubuntu a partir de 22.04, Linux Mint a partir de 21 | `paxon` e `paxon-core` como `.deb` para `amd64` |
| Raspberry Pi OS, 64 bits | ambos os `.deb` para `arm64`, a partir de «bookworm» |
| Raspberry Pi OS, 32 bits | ambos os `.deb` para `armhf`, a partir de «bookworm» |
| Fedora, openSUSE | ambos os `.rpm` |
| Arch Linux | ambos os `.pkg.tar.zst` |
| outras distribuições Linux | `.AppImage` ou `.tar.gz`, a partir de glibc 2.35 |
| macOS a partir do 11 | `.dmg`, para Apple Silicon e Intel |
| Windows 10 e 11 | `Paxon-4.0.4057-windows-x64-setup.exe` |
| Windows 7 SP1 e Windows de 32 bits | `Paxon-4.0.4057-windows7-x86-setup.exe` |

A arquitetura de um Raspberry Pi é indicada por `dpkg --print-architecture`.

## Linux, pacotes da distribuição {#linux}

O `paxon` requer o `paxon-core` na mesma versão; instale os dois em conjunto.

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

O som passa pelo ALSA. As caixas de diálogo de ficheiros precisam de xdg-desktop-portal ou zenity, as atualizações a partir da janela
de `pkexec` (polkit).

Para as portas série, o seu utilizador tem de pertencer ao grupo `dialout` (Arch Linux: `uucp`). A alteração vale a partir do próximo
início de sessão:

```
sudo usermod -aG dialout $USER
```

## Linux, AppImage {#appimage}

Torne o ficheiro executável com `chmod +x Paxon-*.AppImage` e inicie-o. A entrada de menu é criada no primeiro arranque; se o ficheiro
for mudado de sítio, o Paxon ajusta-a no arranque seguinte. Fica em `~/.local/share/applications/paxon.desktop`, o ícone em
`~/.local/share/icons/hicolor`. Se o Paxon estiver instalado como pacote ou já existir aí um `paxon.desktop` próprio, o Paxon não
escreve nada.

## macOS {#macos}

Arraste o Paxon do `.dmg` para a pasta «Aplicações» ou instale-o com o Homebrew:

```
brew install --cask udvlp/tap/paxon
```

O soundmodem precisa de acesso ao microfone, que o macOS pede na primeira utilização.

## Windows {#windows}

O instalador está assinado, com o editor «Open Source Developer Ulf Haueisen». Um Paxon 3 existente não é alterado.

O `.zip` funciona sem instalação: descompacte-o para uma pasta própria e inicie `paxon.exe`. Todos os ficheiros do pacote têm de ficar
na mesma pasta.

## Atualizações {#updates}

O próprio Paxon pode procurar novas versões e instalá-las, ver [Atualizações](page:updates).
