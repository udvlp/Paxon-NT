Os beacons são enviados como tramas UI, uma só vez ou ciclicamente, como texto ou como posição APRS.

## Texto do beacon {#text}

1. Escolha **Ligação › Beacon** e, na lista dos beacons, **Novo**.
2. Escolha em **Canal** o canal de rádio e, por baixo, o indicativo.
3. Deixe o tipo em **Texto** e introduza o texto.
4. **Enviar** envia o beacon uma vez.

**Destino e digipeaters** contém o destino, predefinido como `BEACON`, e a seguir, se necessário, o caminho dos digipeaters como ao
[ligar](page:connecting#path).

## Posição APRS {#aprs}

Na Europa, o APRS funciona sobretudo em 144,800 MHz com AFSK a 1200 bit/s.

![Um beacon como posição APRS](scene:beacon)

1. Escolha **Ligação › Beacon**, **Novo** e depois **Posição APRS**.
2. Introduza em **Posição** o locator, por exemplo `JO40IC`, ou coordenadas como `50.1100 8.6800`. Com o locator só é enviado o centro do
   quadrado, caso não queira publicar a localização exata.
3. Escolha **Símbolo** e **Comentário**.
4. Verifique a pré-visualização da trama e clique em **Enviar**.

Está predefinido o caminho `APRS WIDE2-1`, ou seja, uma repetição por um digipeater. Para estações móveis e portáteis de baixa potência é
habitual `APRS WIDE1-1 WIDE2-1`. Caminhos mais longos sobrecarregam o canal sem necessidade.

Use para o APRS um SSID diferente do das ligações.

## Enviar ciclicamente {#repeat}

**Repetir a cada** define o intervalo, de 1 a 1440 minutos. Para estações fixas são adequados 30 minutos, para beacons de texto antes mais.

Um símbolo à direita na barra de menus indica que há beacons ativos. A lista em **Ligação › Beacon** contém todos os beacons cíclicos com a
última e a próxima emissão. A caixa ativa e desativa um beacon; **Novo**, **Alterar** e **Eliminar** gerem as entradas.

Os beacons terminam com o programa; se o Paxon continuar sem janela [em segundo plano](page:connecting#quit), também eles continuam a ser
enviados. **Enviar também após um reinício** retoma-os no arranque seguinte. Em ambos os casos, o emissor trabalha sem vigilância.

Se um beacon esperar mais de um minuto por um canal livre no soundmodem, num modem AATiS, 6PACK, TNC7multi ou PR430, essa emissão é suprimida.

## Variáveis {#variables}

O texto e o comentário são avaliados de novo em cada emissão:

| Variável | Valor |
|---|---|
| `%T`, `%D` | hora, data |
| `%C` | indicativo próprio |
| `%V`, `%U` | versão e tempo de funcionamento do Paxon |
| `%(weather.txt)` | primeira linha do ficheiro `weather.txt` na pasta `Beacons`, ao lado do ficheiro de definições |
| `%%` | sinal de percentagem |

::: since 4.0.4069
| Variável | Valor |
|---|---|
| `%M` | indicativos com correio à espera na BBS integrada, senão `none` |
:::

Se o ficheiro faltar ou a primeira linha estiver vazia, a emissão é suprimida; a lista mostra o motivo.

## Receber APRS {#others}

O [monitor](page:monitor) descodifica tramas APRS:

- posições com locator, rumo e altitude, também com as casas decimais de `!DAO!`,
- potência, antena e alcance (`PHG`, `RNG`),
- estado e aparelho de estações Mic-E, frases NMEA em bruto de recetores GPS,
- objetos, mensagens, meteorologia e telemetria, esta com os valores tal como enviados.

Não há apresentação em mapa; para isso é possível usar um [programa APRS através do Paxon](page:other-programs).

::: more
As tramas UI enviam-se à mão através do monitor: com o monitor escolhido, **Ligar** define o destino e o caminho.
:::
