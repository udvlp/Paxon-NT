Esta página descreve o PaxNet do ponto de vista de um utilizador. Os comandos seguem o modelo do FlexNet.

## Connect e prompt {#prompt}

Ligue-se ao nó como a qualquer estação. Ele identifica-se com a versão, a saudação e o prompt `=>`.

![Um utilizador no prompt do PaxNet, a seguir para DB0DEF](scene:paxnet-prompt)

Os comandos podem ser abreviados; maiúsculas e minúsculas são equivalentes. Em caso de ambiguidade vale: `C` = `CONNECT`, `D` =
`DESTINATIONS`, `M` = `MYCALL`, `S` = `STAT`. Uma linha vazia faz voltar o prompt.

## Seguir para outra estação {#connect}

| Entrada | Efeito |
|---|---|
| `C DB0DEF` | connect a DB0DEF, o PaxNet escolhe o caminho |
| `C DB0DEF-5` | com SSID |
| `C 2:DL2ABC` | diretamente na porta 2 |
| `C 2:DL2ABC DB0DIG` | na porta 2 através do digipeater DB0DIG |
| `C GIESS` | nó NET/ROM pelo seu alias |
| `C -8` | o mesmo indicativo do nó, SSID 8 |

Sem indicação da porta, o PaxNet procura o caminho por esta ordem: destinos do FlexNet, nós do NET/ROM, últimas estações ouvidas.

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
| `*** loop detected` | o destino é o próprio nó, o indicativo do utilizador, ou o caminho volta para trás |
| `*** too many digis` | mais de seis digipeaters; o nó ocupa dois dos oito campos |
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
| `NODES` | nós do NET/ROM; com `*` em pormenor |
| `NODES DB0NET` | caminho para um nó e de volta |
| `LINKS` | vizinhos com protocolo, número de destinos, custo, tempo e estado |

```
=>dest db0def
*** DB0DEF (0-3) T=2
*** route: DB0XYZ DB0ABC DB0DEF
```

O caminho chega pouco depois da primeira linha, pois é completado pelos nós do percurso.

## Encontrar estações {#stations}

| Comando | Saída |
|---|---|
| `MHEARD` | últimas estações ouvidas, no máximo 25 |
| `MHEARD 1 DL*` | só a porta 1, só os indicativos correspondentes |
| `USERS` | ligações através do nó |
| `FIND DL2ABC` | chama a estação pelos caminhos de procura do nó |

O `FIND` chama durante 35 segundos, no máximo. A resposta indica a porta e o digipeater: `*** DL2ABC found on port 1`.

## Restantes comandos {#others}

| Comando | Saída |
|---|---|
| `CONVERS 7` | passa para o [convers](page:convers), aqui no canal 7 |
| `INFO`, `AKTUELL` | textos do operador |
| `PARMS` | portas com nome, ligações, tramas e quantidade de dados |
| `STAT` | tempo de funcionamento e contadores do nó |
| `BEACONS` | balizas do nó |
| `MYCALL` | indicativo do nó |
| `VERSION` | versão e saudação |
| `SYSOP` | início de sessão do [sysop](page:paxnet-sysop) |
| `HELP` | lista dos comandos ou texto do operador |
| `QUIT` | desligar |

Sem tráfego, o nó desliga ao fim do tempo definido, por predefinição 30 minutos, com `*** Timeout`.
