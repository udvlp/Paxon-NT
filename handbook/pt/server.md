Num computador sem ambiente gráfico basta o core. É operado com a janela de outro computador. Esta página descreve a configuração no Linux,
por exemplo num Raspberry Pi junto ao rádio.

## Requisitos {#needs}

- Linux com systemd, 64 bits (`amd64`, `arm64`) ou 32 bits (`i386`, `armhf`).
- Debian a partir de 12 (`armhf` a partir de 13), Raspberry Pi OS a partir de «bookworm» (32 bits a partir de «trixie»), Ubuntu a partir
  de 22.04 ou outra distribuição com glibc a partir de 2.35.
- Acesso por SSH ou consola com direitos de administrador.
- Paxon com janela num segundo computador.

## Instalar o pacote {#install}

Transfira o pacote `paxon-core` da [página das versões](https://github.com/udvlp/Paxon-NT/releases/latest). A arquitetura é indicada por
`dpkg --print-architecture`; o Raspberry Pi OS de 64 bits é `arm64`.

| Sistema | Comando |
|---|---|
| Debian, Ubuntu, Raspberry Pi OS | `sudo apt install ./paxon-core_<version>_arm64.deb` |
| Fedora | `sudo dnf install ./paxon-core-<version>-1.x86_64.rpm` |
| Arch Linux, Manjaro | `sudo pacman -U paxon-core-<version>-1-x86_64.pkg.tar.zst` |

O pacote cria a conta `paxon` e a pasta de dados `/var/lib/paxon`. O serviço ainda não fica ativado.

## Ativar o serviço {#service}

::: since 4.0.4060
A via curta pergunta pelo acesso para outros computadores e ativa o serviço:

```
sudo paxon-core --setup-core
```

À pergunta sobre o acesso responda `l` para a rede local, `r` para o relay ou `b` para ambos. No fim aparecem a chave, a linha de acesso, o
código QR e o endereço para o portátil; continue aí com [Adicionar outro computador](page:lan#laptop). Se houver uma firewall ativa, abra a
porta indicada, ver [Acesso a partir da rede local](page:server#network). Uma nova execução altera o acesso. Os dispositivos e o PaxNet ficam como estão.

Os passos um a um, à mão:
:::

```
sudo paxon-core --install-service --system
sudo paxon-core --status
```

O core funciona de imediato e após cada arranque do sistema. A sua conta é incluída no grupo `paxon`; depois de iniciar sessão de novo, o
`--status` já não precisa de `sudo`.

## Acesso a partir da rede local {#network}

1. Abra as definições com `sudo paxon-core --edit` e introduza o endereço e a porta:

    ```toml
    [general]
    listen = "0.0.0.0:7040"
    ```

    `0.0.0.0` representa todas as redes do computador, um endereço específico apenas a rede deste. Sem porta vale 7040; sem `listen` só é
    admitido este computador. O core em funcionamento adota uma alteração da linha mesmo sem reiniciar. Depois de guardar, o `--edit`
    verifica o ficheiro e reinicia o serviço.

2. Se houver uma firewall ativa, abra a porta: `sudo ufw allow 7040/tcp`.

3. Autorize o portátil:

    ```
    sudo paxon-core --system --add-client laptop --qr
    ```

A saída contém a chave, a linha de acesso e o código QR. No portátil segue-se
[Adicionar outro computador](page:lan#laptop) com o endereço do servidor.

## Acesso através do relay {#relay}

```
sudo paxon-core --system --relay wss://relay.paxon.app
sudo paxon-core --system --add-client laptop --qr
```

Para isto não são necessários `listen` nem redireção de portas. O primeiro comando mostra o ID do relay; execute-o antes de `--add-client`,
para que a linha de acesso contenha o relay. `--relay off` desativa-o. Sobre a proteção de dados, ver
[Através do relay](page:relay#privacy).

## Servidores para outros programas {#programs}

Sem janela, os [servidores KISS e AGWPE](page:other-programs) ativam-se no ficheiro de definições:

```toml
[programs.kiss]
on = true
port = 8001
network = true
allowed = ["192.168.1.20"]
```

`[programs.agwpe]` tem as mesmas chaves; a predefinição é a porta 8000. `network` abre o servidor a outros computadores, `allowed` limita-o a
endereços ou redes, `radio` a um canal de rádio com o nome indicado por `--check`, e `sent = true` dá aos programas também as tramas enviadas.
`--status` mostra o estado dos servidores.

## Gerir os acessos {#clients}

| Comando | Efeito |
|---|---|
| `sudo paxon-core --system --clients` | lista o nome, a data da autorização e a última ligação |
| `sudo paxon-core --system --remove-client laptop` | bloqueia a chave |
| `sudo paxon-core --system --add-client laptop` | cria uma chave nova, a antiga deixa de ser válida |

`--system` refere-se às definições do serviço. Sem esta opção, os comandos aplicam-se às definições do utilizador com sessão iniciada.

## Configurar dispositivos {#devices}

Os indicativos e os dispositivos configuram-se a partir do portátil em **Ferramentas › Definições**. As portas, os modems e as placas de som
do servidor são listados por `paxon-core --list-devices`.

A conta `paxon` pertence aos grupos `dialout` (Arch Linux: `uucp`), `audio` e `plugdev`. Se uma porta exigir outro grupo, indique-o em
`sudo usermod -aG <group> paxon` e reinicie o serviço.

## Cópia de segurança {#backup}

```
sudo paxon-core --system --backup /root/paxon.zip --with-keys
```

`--with-keys` inclui as palavras-passe e as chaves cifradas e pede uma palavra-passe. Para repor a cópia, o serviço é parado. Nesse caso,
`--with-keys` refere-se apenas às chaves para outros computadores e para o relay; omita-o se o computador não substituir o da cópia:

```
sudo systemctl stop paxon-core
sudo paxon-core --system --restore /root/paxon.zip --with-keys
sudo systemctl start paxon-core
```

## Atualização {#update}

```
sudo paxon-core --install-update latest
```

O comando transfere os pacotes da versão mais recente, verifica-os, instala-os e reinicia o serviço. Em alternativa, o
[portátil atualiza o outro lado](page:manage-access#update). O serviço não se atualiza por si. Se o pacote for removido, o serviço termina.

::: since 4.0.4061
`paxon-core --self-update` encarrega o serviço em execução da mesma atualização e espera até que funcione na nova versão. Não requer
`sudo`; basta que a sua conta pertença ao grupo `paxon`.
:::

## Registo e estado {#log}

| Comando | Saída |
|---|---|
| `paxon-core --status` | estado dos dispositivos, com `--json` legível por máquina; código de saída 0 se funcionar sem erros, 1 em caso de falha, 2 sem core em funcionamento |
| `journalctl -u paxon-core -f` | registo contínuo |
| `sudo paxon-core --check --system` | verificação das definições sem alteração |
| `sudo paxon-core --system --diagnosis problem.zip` | pacote de diagnóstico sem palavras-passe |

Todas as opções estão na [referência](page:reference#core).

## Outros sistemas {#other-systems}

| Sistema | Configuração |
|---|---|
| Linux sem pacote | `paxon-core` do `tar.gz`; AppImage, só como serviço do utilizador: `./Paxon-<version>-x86_64.AppImage --core --install-service --user` |
| Linux sem systemd | `paxon-core --service --config <file>` pelo sistema init; um [exemplo para OpenRC](https://github.com/udvlp/Paxon-NT/blob/main/packaging/linux/paxon-core.openrc) acompanha o código-fonte |
| macOS | `/Applications/Paxon.app/Contents/MacOS/paxon-core --install-service` |
| Windows | opção «Instalar o Paxon Core como serviço» no instalador (não assistido: `/S /SERVICE`); cria também a regra de firewall para redes privadas e de domínio |

## Resolução de problemas {#trouble}

`the core does not start without its settings`
:   Não é possível ler `paxon.toml`. A linha anterior indica o sítio. Corrija-o com `sudo paxon-core --edit`; o próprio serviço volta a tentar
    arrancar.

`Permission denied` em `paxon.toml`
:   `sudo chown paxon:paxon /var/lib/paxon/paxon.toml`

O portátil não alcança o servidor
:   Depois do arranque, o registo contém «listens for other computers on 0.0.0.0:7040». Se a linha faltar, `listen` não está definido ou a
    porta está ocupada. Caso contrário, há uma firewall a bloquear.

O portátil comunica uma chave desconhecida
:   O acesso foi dado sem `--system` e, por isso, não vale para o serviço.
