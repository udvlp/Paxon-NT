Esta página descreve o PaxNet do ponto de vista de um utilizador. Os comandos seguem o modelo do FlexNet.

## Connect e prompt {#prompt}

Ligue-se ao node como a qualquer estação. Ele identifica-se com a versão, a saudação e o prompt `=>`.

![Um utilizador no prompt do PaxNet, a seguir para DB0DEF](scene:paxnet-prompt)

Os comandos podem ser abreviados; maiúsculas e minúsculas são equivalentes. Em caso de ambiguidade vale: `C` = `CONNECT`, `D` =
`DESTINATIONS`, `M` = `MAILBOX`, `MY` = `MYCALL`, `MH` = `MHEARD`, `S` = `STAT`. Uma linha vazia faz voltar o prompt.

::: since 4.0.4070
O prompt, o [convers](page:convers) e a [BBS](page:paxnet-mailbox) respondem da mesma forma:

- As mensagens começam por `*** `, em minúsculas e sem ponto final. Um erro de sintaxe indica a sintaxe,
  `*** usage: CONVERS [channel]`, uma palavra desconhecida remete para a ajuda: `*** unknown command XYZ, H for help`.
- Antes de cada prompt há uma linha vazia, e as respostas de várias linhas ficam entre linhas vazias.
- O que chega sem ter sido pedido (`TALK`, correio novo, uma resposta tardia de `FIND`) fica isolado entre linhas vazias; depois volta o
  prompt.
- As datas escrevem-se `24.12.26 14:05`, as durações `5m`, `4h05m` ou `3d04h`.
- `HELP` escreve em maiúsculas as letras de cada comando que bastam: `MHeard`, `SETSearch`.
- Uma linha vazia interrompe uma saída ainda em curso.

As palavras das outras partes valem também aqui, escritas por extenso: `BYE` e `EXIT` como `QUIT`, `MSG` como `TALK`, `WHO` como `USERS`.
Uma `/` antes de um comando não atrapalha: `/quit`, `/help`, `/who`.
:::

## Seguir para outra estação {#connect}

| Entrada | Efeito |
|---|---|
| `C DB0DEF` | connect a DB0DEF, o PaxNet escolhe o caminho |
| `C DB0DEF-5` | com SSID |
| `C 2:DL2ABC` | diretamente na porta 2 |
| `C 2:DL2ABC DB0DIG` | na porta 2 através do digipeater DB0DIG |
| `C GIESS` | node NET/ROM pelo seu alias |
| `C -8` | o mesmo indicativo do node, SSID 8 |

::: since 4.0.4060
O operador pode criar [comandos próprios](page:paxnet-setup#commands) que ligam a uma determinada estação, por exemplo `DX` ao DX-Cluster.
`HELP` enumera-os.
:::

Sem indicação da porta, o PaxNet procura o caminho por esta ordem: destinos do FlexNet, nodes do NET/ROM, últimas estações ouvidas.

Durante `link setup...`, qualquer entrada interrompe o estabelecimento da ligação. Se o destino desligar, está de novo no prompt:

```
=>c db0net
link setup...
*** connected to DB0NET
...
*** reconnected to DB0XYZ

=>
```

| Mensagem | Causa |
|---|---|
| `*** failure with` | sem resposta do destino |
| `*** busy from` | o destino recusa o connect |
| `*** can't route` | nenhum caminho conhecido |
| `*** no such port` | número de porta desconhecido, ver `PARMS` |
| `*** loop detected` | o destino é o próprio node, o indicativo do utilizador, ou o caminho volta para trás |
| `*** too many digis` | mais de seis digipeaters; o node ocupa dois dos oito campos |
| `Link failure with` | a ligação ao destino caiu |

## Destinos e caminhos {#destinations}

| Comando | Saída |
|---|---|
| `DEST` | todos os destinos do FlexNet com intervalo de SSID e tempo em 1/10 s |
| `DEST DB0*` | seleção, com `*` e `?` como caracteres de substituição |
| `DEST < DB0ABC` | destinos através do vizinho DB0ABC |
| `DEST DB0DEF` | tempo e caminho para DB0DEF |
| `DEST DB0DEF *` | tempo através de cada vizinho |
| `DEST > DB0DEF` | caminho com os tempos dos troços |
| `NODES` | nodes do NET/ROM; com `*` em pormenor |
| `NODES DB0NET` | caminho para um node e de volta |
| `LINKS` | vizinhos com protocolo, número de destinos, custo, tempo e estado |

```
=>dest db0def
*** DB0DEF (0-3) T=2
*** route: DB0XYZ DB0ABC DB0DEF
```

O caminho chega pouco depois da primeira linha, pois é completado pelos nodes do percurso.

## Encontrar estações {#stations}

| Comando | Saída |
|---|---|
| `MHEARD` | últimas estações ouvidas, no máximo 25 |
| `MHEARD 1 DL*` | só a porta 1, só os indicativos correspondentes |
| `USERS` | ligações através do node |
| `FIND DL2ABC` | procura uma estação |

O `FIND` procura primeiro nas ligações do node, no convers e nos destinos: `*** DL2ABC is connected on port 19`. Se a estação não estiver aí,
o node chama-a pelos seus caminhos de procura durante 35 segundos, no máximo. A resposta indica a porta e o
digipeater em que a estação está, `*** DL2ABC found on port 1 via DB0ABC`, ou quando foi ouvida pela última vez. Uma linha vazia termina a
procura.

::: since 4.0.4061
O convers mostra as estações sem SSID. Com SSID, `FIND DL2ABC-7`, o node continua por isso a procurar e só menciona o convers se não
encontrar a estação: `*** DL2ABC-7 not found, DL2ABC is in the convers at db0abc`.
:::

::: since 4.0.4060
| Comando | Saída |
|---|---|
| `SETSEARCH` | caminhos de procura do `FIND`; o sysop altera-os com `WRITE S` |
:::

::: since 4.0.4064
| Comando | Saída |
|---|---|
| `FIND DL2ABC DB0ABC` | procura a estação só em DB0ABC; o node encontra o caminho como com `CONNECT` |
:::

## Restantes comandos {#others}

| Comando | Saída |
|---|---|
| `CONVERS 7` | passa para o [convers](page:convers), aqui no canal 7 |
| `INFO`, `AKTUELL` | textos do operador |
| `PARMS` | portas com nome, tipo, ligações, tramas e quantidade de dados |
| `STAT` | tempo de funcionamento e contadores do node |
| `BEACONS` | beacons do node |
| `MYCALL` | indicativo do node |
| `VERSION` | versão, sistema e copyright |
| `SYSOP` | início de sessão do [sysop](page:paxnet-sysop) |
| `HELP` | lista dos comandos ou texto do operador |
| `QUIT` | desligar |

::: since 4.0.4063
| Comando | Saída |
|---|---|
| `HELP FIND` | pormenores de um comando, em inglês; também abreviado (`H F`) e para os comandos próprios do operador |

O node só explica os comandos do sysop depois do início de sessão.
:::

::: since 4.0.4065
| Comando | Saída |
|---|---|
| `LINKS *` | há quanto tempo cada link está ativo e os seus últimos 16 tempos de ida e volta em 1/10 s, o mais recente primeiro |
| `PARMS` | mostra `down` em vez do número de ligações numa porta em falha |
| `PARMS *` | tramas I por porta: enviadas e repetidas, percentagem sem repetição, recebidas e recebidas de novo, links perdidos |
| `TALK DL2ABC Olá` | envia uma linha a DL2ABC; sem SSID, a todos os SSID |

`TALK` chega às estações no prompt e no convers. Uma estação ligada mais além não recebe nada, para que a linha não perturbe os seus dados.
:::

::: since 4.0.4069
| Comando | Saída |
|---|---|
| `MAILBOX` | leva à [BBS](page:paxnet-mailbox) do node, tal como `BBS` |

Se estiver desligada, o node responde `*** unknown command`.
:::

::: since 4.0.4070
| Comando | Efeito |
|---|---|
| `WIDTH 40` | colunas do seu ecrã; abaixo de 80 o node parte as suas respostas nos espaços, com `0` nunca |
| `CHARSET utf8` | conjunto de caracteres do seu ecrã: `iso`, `ibm`, `utf8` ou `ascii`; nele chegam as linhas de `TALK` |

Sem valor, ambos mostram o que vale, `SET` mostra os dois. Valem também no [convers](page:convers#display) e para as listas da
[BBS](page:paxnet-mailbox#others); o node guarda-os para cada indicativo.

`TALK` chega como `*** talk from DL2ABC: Olá`. O node despede-se com `73 de DB0XYZ`.
:::

::: since 4.0.4074
| Comando | Efeito |
|---|---|
| `LOGIN` | início de sessão com palavra-passe numa porta que o exige, por exemplo no [acesso de utilizadores AXUDP](page:paxnet-ports#login) |

Até lá, o node responde aí com `*** LOGIN first` a `CONNECT`, `CONVERS`, `MAILBOX`, `TALK`, `FIND`, `WIDTH`, `CHARSET`, `SYSOP` e aos comandos
próprios do operador. A palavra-passe é dada pelo sysop. O pedido é o de [`SYSOP`](page:paxnet-sysop#login); o Paxon responde-lhe sozinho se
para o node estiver introduzida uma palavra-passe do tipo **Utilizador** com o método `BayCom`, ver [Palavras-passe](page:passwords).
:::

Sem tráfego, o node desliga ao fim do tempo definido, por predefinição nunca, com `*** timeout`.
