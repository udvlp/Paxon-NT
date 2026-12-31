Teclas, [pastas e ficheiros](page:reference#files) e [opções da linha de comandos](page:reference#command-line). No macOS, `Cmd` corresponde à
tecla `Ctrl`.

## Canais {#channels}

| Tecla | Efeito |
|---|---|
| `F1` a `F10` | canal 1 a 10 |
| `Shift` e `F1` a `F10` | canal 11 a 20 |
| `Ctrl` e `F1` a `F10` | canal 21 a 30 |
| `F12` | monitor e estações ouvidas |
| `Esc` | linha de comandos: `c DB0XYZ` liga, `d` desliga |

## Área de entrada {#input}

| Tecla | Efeito |
|---|---|
| `Enter` | envia a linha em que está o cursor |
| `Ctrl` e `Enter` | nova linha sem enviar |
| `Ctrl`, `Shift` e `Enter` | envia a linha sem o CR final |
| `Ctrl` e `1` a `9` | envia o bloco de texto 1 a 9 |
| `Ctrl`, `Shift` e `1` a `0` | insere o bloco de texto 1 a 10 na área de entrada |

## Consola {#output}

| Tecla | Efeito |
|---|---|
| `Tab` | da consola para a área de entrada |
| `Shift` e `Tab` | da área de entrada para a consola |
| `Page Up`, `Page Down` | uma página para trás ou para a frente |
| `Ctrl` e `Page Up`, `Page Down` | uma linha para trás ou para a frente |
| `Ctrl` e `Home`, `End` | para o início ou para o fim |
| `Ctrl` e `F` | procurar |
| `Ctrl` e `G` | continuar a procurar |
| `Ctrl` e `+`, `-` | letra maior ou menor |
| `Ctrl` e `0` | tamanho de letra definido |
| `Ctrl` e `E` | eco local ativo ou inativo |
| `Ctrl` e `H` | mostra dados sobre a ligação |

## Listas da BBS {#mailbox}

| Tecla | Efeito |
|---|---|
| `F11` | para a última lista, de novo: para o fim |
| `R` ou barra de espaços | marcar a mensagem para ler |
| `E` | marcar a mensagem para eliminar |
| `Enter` | enviar os comandos para as marcações |
| `Ctrl` e `Seta para cima`, `Seta para baixo` | lista anterior ou seguinte |

## Editar texto {#edit}

| Tecla | Efeito |
|---|---|
| `Ctrl` e `C` | copiar |
| `Ctrl` e `X` | cortar |
| `Ctrl` e `V` | colar |
| `Ctrl` e `A` | selecionar tudo |

## Nas caixas de diálogo {#dialogs}

| Tecla | Onde | Efeito |
|---|---|---|
| `F1` a `F12` | **Ligar** | escolhe o canal de rádio |
| `Ctrl` e `Seta para cima`, `Seta para baixo` | lista de dispositivos | desloca o dispositivo |
| `Ins`, `Del` | lista de estações | adiciona uma estação ou remove-a |
| `Enter` | estações ouvidas | abre **Ligar** com a estação |

::: since 4.0.4058
`F1` abre no browser a página do manual sobre a caixa de diálogo ou sobre a página que esta mostra, **Info › Manual** abre o índice. Em
**Ligar** e **Enviar**, `F1` escolhe um canal, tal como na janela principal.
:::

As letras sublinhadas são teclas de acesso: `Alt` e `F` abre o menu **Ficheiro**. No macOS não existem.

::: since 4.0.4064
As colunas de uma lista deslocam-se arrastando o cabeçalho com o rato; a linha entre dois cabeçalhos altera a largura. O Paxon
memoriza a ordem.
:::

## Experiências {#experiments}

**Ferramentas › Definições › Avançado › Experiências** ativa funções que ainda estão em teste. Podem mudar ou ser retiradas. Uma experiência
vale para o core e, portanto, para todas as suas janelas.

A caixa de diálogo indica o que faz cada experiência. Uma caixa a cinzento significa que o core ligado não contém a experiência; o texto por
baixo indica em que computador ele funciona. Quando uma experiência é desativada, **Aplicar** remove também o que foi configurado com ela.

## Pastas e ficheiros {#files}

As definições e os dados estão numa só pasta:

| Sistema | Pasta |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

| Ficheiro ou pasta | Conteúdo |
|---|---|
| `paxon.toml` | indicativos, dispositivos, canais, textos, pastas, experiências |
| `client.toml` | aspeto, sons, notificações, ecrã de arranque, procura de novas versões |
| `state.toml`, `client.state.toml` | ligações guardadas, posições das janelas, últimas entradas usadas |
| `paxon.toml.bak` | definições antes de uma conversão ou importação |
| `paxon.toml.broken` | definições ilegíveis; o Paxon começa então com as predefinições |
| `paxon-cores.toml` | outros computadores em que este Paxon trabalha, com as respetivas chaves |
| `paxon-clients.toml`, `paxon-relay.key` | chaves dos computadores autorizados, chave para o relay |
| `paxon-mailbox` | mensagens e utilizadores da [BBS do PaxNet](page:paxnet-mailbox) |
| `paxon-paxnet.state` | ligações do PaxNet entre o fim e o arranque seguinte |
| `paxon-convers.toml` | o que os visitantes definiram no [convers](page:convers): `/personal`, largura, conjunto de caracteres |
| `paxon-axudp-10093.state` | estações do [acesso de utilizadores AXUDP](page:axudp-users) com os seus endereços; em vez de 10093, a sua porta UDP |
| `Database` | base de dados de estações |
| `Station Keys` | chaves PGP públicas das estações |
| `Sound` | sons |
| `Text Buffers` | texto das consolas e conteúdo das áreas de entrada |
| `Incomplete Files` | ficheiros incompletos para a retoma |
| `Backups` | estado antes de repor uma [cópia de segurança](page:backup) |
| `paxon.log`, `paxon-core.log` | registos, com a extensão `.old` o anterior |

Os ficheiros recebidos estão na [pasta de receção](page:receive-files#folder). Termine o Paxon antes de alterar ficheiros à mão.

::: warning
A pasta contém palavras-passe e chaves sem cifra. Para comunicar erros, entregue apenas o
[pacote de diagnóstico](page:backup#diagnosis).
:::

## Linha de comandos {#command-line}

Opções de `paxon`:

| Opção | Efeito |
|---|---|
| `--config test.toml` | usa este ficheiro de definições, por exemplo para um segundo indicativo |
| `--lang EN` | arranca nesta língua: `DE`, `EN`, `FR`, `ES`, `IT`, `PT` ou `NL` |
| `--import-registry` | importa de novo as definições do [Paxon 3](page:from-paxon3) |
| `--import-reg old.reg` | importa-as de uma exportação do Editor de Registo |
| `--version` | mostra a versão |

A cada ficheiro de definições pertencem ficheiros acompanhantes próprios; a `test.toml`, portanto, `test.client.toml`, `test.state.toml` e
`test.client.state.toml`. Com ficheiros de definições diferentes em pastas separadas, o Paxon pode funcionar várias vezes ao mesmo tempo. No
macOS, o programa está em `Paxon.app/Contents/MacOS`.

## Paxon sem janela {#core}

O `paxon-core` serve os dispositivos e as ligações e, normalmente, é iniciado pela janela. A execução direta destina-se a computadores sem
ambiente gráfico:

| Opção | Efeito |
|---|---|
| `--config FILE` | usa este ficheiro de definições |
| `--listen ADDRESS` | aceita neste endereço ligações de janelas noutros computadores, por predefinição na porta 7040 |
| `--foreground` | mostra o registo também no terminal |
| `--install-service`, `--uninstall-service` | instala ou remove o core como serviço |
| `--service-status` | mostra o estado do serviço |
| `--system`, `--user` | escolhe o serviço de todo o sistema ou o do utilizador |
| `--take-data FILE` | entrega ao serviço de todo o sistema os dados destas definições |
| `--replace-data` | substitui os dados que o serviço já tenha; ficam na subpasta `before <data>` |
| `--setup-paxnet` | configura o PaxNet por perguntas |
| `--edit` | abre as definições num editor e verifica-as antes de as aplicar |
| `--check` | verifica as definições sem alteração |
| `--list-devices` | lista portas série, modems e placas de som |
| `--status` | mostra o estado do core em funcionamento; com `--json` legível por máquina |
| `--node CALLSIGN` | abre o prompt do PaxNet como sysop |
| `--add-client NAME` | cria uma chave para outro computador; com `--qr` também como código QR |
| `--remove-client NAME`, `--clients` | revoga uma chave, lista todas |
| `--relay URL` | define o relay através do qual o core está acessível; `off` desativa-o |
| `--backup FILE` | cria uma cópia de segurança; com `--with-texts` inclui os textos, com `--with-keys` as palavras-passe e as chaves |
| `--restore FILE` | repõe uma cópia de segurança; com `--with-keys` também as chaves para outros computadores e para o relay, só se este computador substituir o da cópia |
| `--diagnosis FILE` | escreve um pacote de diagnóstico |
| `--install-update VERSION` | instala no Linux esta versão ou, com `latest`, a mais recente |
| `--version`, `--help` | mostra a versão ou a ajuda |

::: since 4.0.4069
`--without-mail` deixa de fora as mensagens da BBS do PaxNet com `--backup` e mantém inalteradas as existentes com `--restore`.
:::

::: since 4.0.4060
`--setup-core` pergunta pelo acesso para outros computadores, na rede local ou através de um relay, e configura o serviço, ver
[Servidor e Raspberry Pi](page:server#service). Trabalha com as mesmas definições que `--setup-paxnet`.
:::

::: since 4.0.4061
`--self-update` instala a versão mais recente através do core em execução, sem direitos de administrador se for o serviço do sistema, ver
[Atualização](page:server#update). Se nenhum core estiver em execução, substitui ele próprio uma AppImage ou a aplicação do macOS, inicia o
instalador no Windows e exige `sudo` com os pacotes Linux. Não atualiza um ZIP nem um `tar.gz`.
:::

::: since 4.0.4066
`--check --ports` verifica os dispositivos do core em funcionamento sem emitir e indica a solução para cada ponto, ver
[Verificar](page:devices#check). A saída está em inglês; os códigos de saída são os de `--status`: 0 sem erros, 1 com erros, 2 sem core em
funcionamento.
:::

::: since 4.0.4071
`paxon-core --api` e `--mcp` ligam scripts e agentes de IA ao core em funcionamento, `--files PASTA` abre-lhes uma pasta para ficheiros,
`--access FICHEIRO` leva ao core de outro computador com a linha de acesso deste ficheiro, ver [Scripts e agentes de IA](page:scripts).
:::

`--status` e `--node` usam o core em funcionamento do utilizador, senão o do serviço de todo o sistema, e não iniciam nenhum. `--setup-paxnet` e
`--edit` trabalham com as definições do serviço de todo o sistema (macOS: do utilizador), todas as outras sem `--system` com as do utilizador.
`--listen` vale para esta execução em vez de `listen` no ficheiro de definições, em conjunto com `--install-service` permanentemente.
`--install-service --system` reinicia um serviço que já esteja em funcionamento.

Os pacotes Linux contêm uma página de manual: `man paxon-core`.

A configuração de um computador sem ambiente gráfico é descrita em [Servidor e Raspberry Pi](page:server) e
[PaxNet sem ambiente gráfico](page:paxnet-headless).
