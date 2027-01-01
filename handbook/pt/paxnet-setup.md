Esta página configura um node com um canal para utilizadores. Os vizinhos e outras funções seguem-se nas páginas seguintes.

## Requisitos {#needs}

- Pelo menos um [dispositivo adequado](page:paxnet-overview#channels), configurado e operacional.
- Um indicativo para o node. Os indicativos com SSID que constam como próprios em **Ferramentas › Definições** ficam com o terminal; o
  PaxNet não os aceita.

## Ligar o node {#switch-on}

1. Escolha **Ferramentas › PaxNet**.
2. Introduza o indicativo em **Indicativo (sem SSID)**, por exemplo `DB0XYZ`.
3. Defina com **SSID de** e **a** o intervalo a que o node responde. Identifica-se com o primeiro SSID.
4. Marque **Ligar o PaxNet**.
5. Verifique em **Canais** em que canais o PaxNet trabalha e se aí está marcada a opção **Os utilizadores podem ligar-se**.
6. Clique em **OK**.

![O PaxNet com indicativo, intervalo de SSID e palavra-passe de sysop](scene:paxnet)

A caixa de diálogo mostra o estado «Pronto - DB0XYZ» assim que o node estiver a funcionar.

::: tip
Preveja um intervalo de SSID generoso. O [convers](page:convers-partners#call) ocupa um segundo SSID para os vizinhos diretos, e uma
[BBS](page:paxnet-local) pode receber mais um. O FlexNet anuncia todo o intervalo como um só destino.
:::

## Testar {#test}

O PaxNet aparece na caixa de diálogo **Ligar** como um canal próprio, «PaxNet».

1. Escolha **Ligação › Ligar**, como canal «PaxNet» e como estação o indicativo do node.
2. No prompt `=>`, `PARMS` mostra as portas com os seus contadores e `HELP` os comandos.
3. Verifique o connect a partir de fora, via rádio ou de uma segunda estação.

Neste canal é [sysop](page:paxnet-sysop#local) sem palavra-passe. O canal leva também através do node: como estação pode ser indicado
qualquer destino que o PaxNet conheça.

## Saudação e textos {#texts}

A página **Textos** contém:

| Campo | Utilização |
|---|---|
| **Saudação** | fica na primeira linha, depois de «PaxNet» e da versão |
| **Resposta a INFO** | localização, frequências, operador |
| **Resposta a AKTUELL** | novidades |
| **Resposta a HELP** | vazio: lista dos comandos |

A saudação deve ser curta; é enviada em cada connect. Os campos só quebram as linhas longas no ecrã; os fins de linha e as linhas vazias são
enviados tal como foram introduzidos.

## Comandos próprios {#commands}

::: since 4.0.4060
A página **Comandos** contém comandos do prompt que ligam a uma determinada estação, por exemplo a BBS ou o DX-Cluster, um por linha,
`nome [porta:]indicativo [digipeaters]`:

| Linha | Efeito |
|---|---|
| `DX DB0ABC-6` | `DX` liga como `C DB0ABC-6` |
| `M -8` | `M` liga como `C -8` ao SSID 8 do node, ver [BBS](page:paxnet-local#own-ssid) |
| `BOX 2:DB0MBX-8 DB0DIG` | na porta 2 através do digipeater DB0DIG |

- O nome tem no máximo 12 letras e algarismos e pode ser abreviado.
- Tem prioridade sobre as abreviaturas dos comandos integrados: se `M` leva a outra BBS, a integrada continua acessível como `MA`.
- Não são possíveis os comandos integrados por extenso nem `C`, `H`, `Q` e `SY`.
- `HELP` enumera os comandos próprios enquanto **Resposta a HELP** estiver vazio.
- Por rádio, o sysop edita-os com `READ M` e `WRITE M`.
:::

## Definições {#settings}

| Definição | Significado |
|---|---|
| **SSID de**, **a** | SSID do node, 0 a 15 |
| **Desligar após** | minutos sem tráfego até um utilizador ser desligado, por predefinição 0 = nunca |
| **Ligações por estação** | ligações simultâneas de uma estação, por predefinição 16, 0 = sem limite |
| **Palavra-passe de sysop** | pelo menos 20 caracteres, ver [Sysop](page:paxnet-sysop#password) |

## Resolução de problemas {#trouble}

«Nenhum indicativo próprio indicado para o PaxNet»
:   O campo **Indicativo (sem SSID)** está vazio ou não contém um indicativo válido.

As estações não recebem resposta ao connect
:   O node só responde aos SSID do intervalo. Verifique também o estado do dispositivo e o [monitor](page:monitor).

As estações recebem um `DM`
:   No canal falta **Os utilizadores podem ligar-se**, a estação consta da [lista de bloqueio](page:paxnet-operation#blocked) ou atingiu o
    número de ligações permitido.

Em vez do prompt responde o terminal
:   O indicativo com este SSID consta também dos indicativos próprios do Paxon.
