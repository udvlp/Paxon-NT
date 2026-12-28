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

## Ping {#ping}

::: since 4.0.4065
O ping envia a uma estação cinco tramas TEST, uma após a outra, sem ligação. A estação remota devolve cada uma (AX.25 2.2):

1. Escolha **Ferramentas › Ping**, ou **Ping** no menu de contexto de uma estação na lista das estações ouvidas.
2. Verifique **Estação e caminho** (digipeaters depois do indicativo), **Indicativo próprio** e **Canal**.
3. Clique em **Iniciar**.

![Ping para DB0ABC: uma trama ficou sem resposta](scene:ping)

O **Tempo de ida e volta** conta desde a entrega da trama ao dispositivo até à resposta, incluindo portanto a espera pelo canal livre e
ambas as transmissões. Se nada chegar durante 10 segundos após a transmissão, mais 10 segundos por cada digipeater, a trama é considerada
sem resposta e segue-se a próxima.

As estações anteriores ao AX.25 2.2 muitas vezes não conhecem `TEST` e ficam em silêncio. A falta de resposta não significa, por isso, que o
percurso esteja com problemas. Os TNC em hostmode e o PC/FlexNet não são oferecidos: neles é o dispositivo que forma as tramas.
:::
