O Paxon mantém uma lista de todas as estações ouvidas e reconstitui, a partir das tramas no canal, o texto das ligações de terceiros.

## Estações ouvidas {#heard}

`F12` mostra a lista por baixo do monitor, com a última estação ouvida em primeiro lugar:

![A lista das estações ouvidas](scene:heard)

| Coluna | Significado |
|---|---|
| **Ouvida** | hora, nas entradas mais antigas com a data |
| **Canal** | canal de rádio |
| **Caminho** | **direto** ou os digipeaters percorridos |
| **Tramas** | número de tramas recebidas |
| **Sinal** | nível e qualidade da última trama, com o soundmodem e com AXUDP versão 2 (neste caso, do recetor remoto) |

Um duplo clique abre **Ligar** com o indicativo, o caminho dos digipeaters invertido e o canal de rádio. A ligação ocupa o próximo canal
livre.

**direto** só significa que recebe a estação sem digipeater; o caminho inverso pode ser pior.

## Seguir ligações {#follow}

**Ver › Seguir uma ligação** junta o texto dos dois sentidos pela ordem correta e retira as repetições:

![DL2ABC-7 lê na BBS DB0ABC](scene:follow)

A janela mostra primeiro a ligação mais recente, incluindo as tramas já recebidas; as outras podem ser escolhidas em **Ligação**. As tramas
não recebidas estão assinaladas com «faltam tramas aqui».

A partir do monitor, **Seguir uma ligação** no menu de contexto de uma trama abre a janela para a respetiva ligação.

::: tip
O AX.25 transmite sem cifra. Também as suas ligações podem ser lidas desta forma por qualquer estação ao alcance.
:::
