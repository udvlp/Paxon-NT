Por predefinição, o Paxon termina com a última janela. Para operação à distância ou sem vigilância, o core pode funcionar
independentemente dela.

## Definir o modo de funcionamento {#modes}

1. Clique no nome do computador, à direita na barra de menus, e escolha **Acessível a partir de outros computadores**.
2. Na página **Funcionamento sem janela**, escolha um dos quatro modos.
3. Clique em **OK** ou **Aplicar**.

![A página «Funcionamento sem janela» com os quatro modos](scene:without-window)

**só enquanto houver uma janela aberta**
:   Predefinição. Ao sair, o Paxon guarda as ligações abertas e continua-as no arranque seguinte, desde que a estação remota ainda
    mantenha o link. Se o [PaxNet](page:paxnet-overview) estiver ligado, o core continua até terminar a sessão.

**depois de fechar, até terminar a sessão**
:   O core continua ativo em segundo plano depois da última janela. Uma nova janela assume as ligações existentes.

**a partir do seu início de sessão, também sem janela (serviço para si)**
:   O core arranca com o início de sessão e usa as definições, os direitos e a placa de som da sua conta de utilizador.

**a partir do arranque do computador, mesmo sem sessão (serviço do computador)**
:   O core arranca com o sistema. Este modo é adequado para um computador do rádio em que ninguém inicia sessão.

Por baixo, «Agora» mostra o modo atual, o tempo de funcionamento e o número de janelas. Ao mudar de modo, o Paxon remove o serviço
anterior; os dados deste mantêm-se.

## Serviço para si {#user-service}

| Sistema | Implementação |
|---|---|
| Linux | unit systemd `paxon-core.service` do utilizador |
| macOS | LaunchAgent `app.paxon.core`, nas definições do sistema, nos itens de início de sessão |
| Windows | tarefa no início de sessão |

O systemd termina os serviços de um utilizador com a última sessão deste. Se o core tiver de funcionar para além disso, execute
`loginctl enable-linger`.

## Serviço do computador {#system-service}

A configuração exige direitos de administrador. O serviço trabalha com uma conta própria e passa as definições, as estações e os textos
para a sua pasta de dados:

| Sistema | Pasta de dados | Acesso para janelas deste computador |
|---|---|---|
| Linux | `/var/lib/paxon` | membros do grupo `paxon` |
| macOS | `/Library/Application Support/Paxon NT` | membros do grupo `_paxon` |
| Windows | `%ProgramData%\Paxon NT` | o utilizador que configurou o serviço |

No Linux e no macOS, o Paxon inclui a sua conta no grupo; isto tem efeito depois de iniciar sessão de novo. No serviço, a pasta de receção e
a pasta dos comandos remotos ficam também na pasta de dados (`received` para os ficheiros recebidos).

Se o serviço ainda tiver dados de uma configuração anterior, o Paxon pergunta se os atuais devem substituí-los. Os substituídos ficam na
subpasta `before <data>` da pasta de dados, também as chaves de outros computadores; o serviço deixa então de as conhecer.

Uma janela com o ficheiro de definições padrão trabalha depois com o serviço em funcionamento, em vez de iniciar um core próprio. No Windows,
o serviço chama-se `PaxonCore`, funciona com a conta `LocalService` e recebe a regra de firewall «Paxon NT Core» para redes privadas e de
domínio.

::: warning
No macOS, um serviço do computador não tem acesso ao microfone. Com o [soundmodem](page:soundmodem) é aí necessário
**a partir do seu início de sessão, também sem janela**. No Linux, o serviço acede diretamente à placa de som através do ALSA; se uma sessão
gráfica a ocupar, escolha igualmente o serviço para a sua conta.
:::

A configuração só é possível com o ficheiro de definições padrão, não numa janela iniciada com `--config` nem a partir de uma AppImage.

## Pergunta ao sair {#exit}

Se o core terminar com a janela e ainda houver uma ligação, o Paxon pergunta ao fechar:

- **Continuar em segundo plano** mantém as ligações sem janela.
- **Sair** guarda-as para o arranque seguinte.

**Não perguntar mais** adota a resposta em permanência. No caso de continuar em segundo plano, isso corresponde ao segundo modo.

## Terminar o core {#stop}

**Parar o Paxon completamente**, na mesma página, termina o core e todas as janelas; também as de outros computadores perdem a ligação. Um
serviço configurado volta a arrancar no próximo início de sessão ou no próximo arranque do computador.

## Resolução de problemas {#trouble}

«A sua conta de utilizador não pode trabalhar com ele»
:   A conta não pertence ao grupo do serviço, ou ainda não iniciou sessão de novo depois de ter sido incluída.

O serviço não arranca
:   A causa está em `paxon-core.log` na pasta de dados, no Linux também em `journalctl -u paxon-core`, no macOS no registo do sistema, no
    Windows no Visualizador de Eventos, na origem `PaxonCore`. Aí constam também as ligações recusadas.

A porta série não está acessível no serviço
:   No Linux, a conta `paxon` tem de pertencer ao grupo do dispositivo, em geral `dialout`: `sudo usermod -aG dialout paxon`, depois
    `sudo systemctl restart paxon-core`.
