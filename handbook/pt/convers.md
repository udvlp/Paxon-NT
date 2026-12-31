O convers é uma conferência em canais. O PaxNet contém um servidor de convers próprio, segundo o protocolo do ppconvers, que pode ser ligado
aos de outros nodes.

## Entrar {#start}

No prompt do node, `CONVERS 7` passa para o canal 7; sem número, para o canal 0. São válidos os números 0 a 32767.

![Canal 7 do convers com participantes em dois nodes](scene:convers)

- O texto sem `/` vai para todos os que estão no canal.
- `/personal Anna, Sample City` dá a conhecer o nome e a localização; o servidor memoriza o texto de forma permanente.
- `/quit` termina o convers e leva de volta ao prompt.

Os comandos podem ser abreviados. O limite de inatividade do node não se aplica no convers.

::: since 4.0.4070
As linhas do servidor começam por `*** `, em minúsculas e sem ponto final, como no [prompt](page:paxnet-visitor#prompt). À entrada indica
o número de participantes e o canal; à saída escreve `*** 73 de db0xyz`.

- `/help who` mostra as linhas da ajuda sobre um comando; a ajuda escreve em maiúsculas as letras que bastam.
- `/mail` leva diretamente à [BBS](page:paxnet-mailbox) do node, se este tiver uma.
- Uma linha que contenha apenas `quit`, `bye`, `exit` ou `help` não vai para o canal: o servidor indica o comando com `/`.
:::

::: since 4.0.4069
Outros nodes e servidores desligam quem não envia nada durante muito tempo. Por isso, no convers o Paxon envia uma linha vazia 25 minutos
após a última linha própria; ninguém a vê, nem no próprio ecrã. No chat do BPQ não o faz.
:::

## Canais {#channels}

| Comando | Efeito |
|---|---|
| `/channel 9` | entra no canal 9 ou torna-o o canal atual; os restantes mantêm-se |
| `/leave 9` | sai do canal 9 |
| `/list` | canais com tema e participantes |
| `/topic Antennas` | define o tema, `/topic @` elimina-o |
| `/invite dl2abc` | convida para o canal atual |

## Participantes {#users}

| Comando | Saída |
|---|---|
| `/who` | canais e participantes |
| `/who *` | participantes do canal atual, em pormenor |
| `/who @db0abc` | participantes num servidor |
| `/online` | todos os participantes, um por linha |
| `/whois dl2abc` | dados sobre um participante |
| `/notify +dl2abc` | avisa quando a estação aparecer |
| `/filter +dl3abc` | oculta o que ela escreve, com `-` volta a mostrá-lo |

## Mensagens {#messages}

| Comando | Efeito |
|---|---|
| `/msg dl2abc text` | mensagem privada |
| `/msg #9 text` | para outro canal em que tenha entrado |
| `/query dl2abc` | tudo o que se segue vai só para esta estação, `/query` anula-o |
| `/all text` | para todos os canais em que tenha entrado |
| `/me takes it down` | descrição de uma ação |
| `/away dinner` | indica que está ausente, `/away` anula-o |

As mensagens privadas só são privadas dentro do convers. Via rádio, qualquer pessoa as pode ler.

## Modos do canal {#modes}

Quem abre um canal a partir do 1 é o operador deste. `/mode` mostra os modos, `/mode +pt` ativa-os, `/mode -p` anula-os.

| Modo | Significado |
|---|---|
| `p` | entrada só por convite |
| `t` | só os operadores definem o tema |
| `m` | só os operadores escrevem |
| `s` | número oculto para quem está fora |
| `i` | canal invisível para quem está fora |
| `l` | só neste servidor |

`/mode o dl2abc` nomeia mais um operador.

## Apresentação {#display}

| Comando | Efeito |
|---|---|
| `/width 0` | deixa a quebra de linha ao terminal, caso contrário o número de colunas |
| `/charset utf8` | conjunto de caracteres: `iso`, `ibm`, `utf8` ou `ascii`; para o Paxon é adequado `iso` |
| `/verbose` | mostrar ou não quem entra e sai |

::: since 4.0.4070
`/width` e `/charset` valem para todo o node: no [prompt](page:paxnet-visitor#others) e na BBS são `WIDTH` e `CHARSET`.
:::

::: since 4.0.4066
O Paxon apresenta da mesma forma o convers de todos os nodes: o texto de uma mensagem começa sempre após 10 caracteres, também nas
linhas seguintes e com indicativos curtos.
:::

::: since 4.0.4069
O Paxon mostra as linhas próprias como o servidor mostra as dos outros: com dois pontos após o indicativo ou, logo que chegue uma linha sem
eles, sem dois pontos.
:::

## Rede e servidores {#net}

| Comando | Saída |
|---|---|
| `/hosts` | servidores da rede com tempo e número de participantes |
| `/hosts db0def` | caminho para um servidor |
| `/links` | links deste servidor |
| `/sysinfo db0abc` | informações do operador |
| `/time`, `/uptime`, `/version` | hora, tempo de funcionamento e versão do servidor |
| `/beep` | sinal sonoro para teste |
| `/help` | lista dos comandos |

Os números habituais numa rede são definidos pelos operadores desta.
