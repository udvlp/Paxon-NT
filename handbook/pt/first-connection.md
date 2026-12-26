Esta página mostra uma sequência completa: ligação a um digipeater, comando, fim da ligação. No exemplo, `DL1ABC` chama o digipeater
`DB0XYZ`.

## Requisitos {#before}

- um indicativo próprio em **Ferramentas › Definições › Geral**,
- um dispositivo operacional em **Ferramentas › Definições › Dispositivos**.

O símbolo da antena, à direita na barra de menus, tem um ponto verde quando todos os dispositivos estão prontos. Com um ponto vermelho,
a dica de contexto indica o dispositivo afetado e a causa.

## Estabelecer a ligação {#connect}

1. Escolha um canal livre na barra de canais.
2. Escolha **Ligação › Ligar** ou **Ligar** na barra de comandos.
3. Introduza o indicativo em **Estação**: `DB0XYZ`.
4. Escolha o indicativo e o SSID em **Indicativo próprio**.
5. Escolha o canal de rádio em **Canais**.
6. Clique em **OK**.

![A caixa de diálogo «Ligar» com a estação DB0XYZ](scene:connect)

O Paxon envia `SABM`, a barra de estado mostra **A ligar...**. Com o `UA` da estação remota, a ligação está estabelecida:

```
DL1ABC: Ligado a DB0XYZ
```

::: tip
Os digipeaters do caminho seguem-se ao destino: `DB0XYZ DB0ABC` chama `DB0XYZ` através de `DB0ABC`, ver
[Estação e caminho](page:connecting#path).
:::

## Comandos para a estação remota {#command}

O que escrever na área de entrada, por baixo da consola, é enviado com `Enter`. O conjunto de comandos depende do software da estação
remota; na maioria dos digipeaters, `h` devolve um resumo e `mh` as últimas estações ouvidas.

![Ligado a DB0XYZ, o comando mh e a respetiva resposta](scene:main-connected)

O texto enviado aparece a vermelho na consola, o recebido a azul. As tramas correspondentes, com confirmações e repetições, estão no
[monitor](page:monitor).

## Terminar a ligação {#disconnect}

**Ligação › Desligar** ou **Desligar** na barra de comandos envia `DISC`. Após a confirmação, a consola comunica:

```
DL1ABC: Desligado de DB0XYZ
```

A maioria dos digipeaters também desliga com o comando `q`. O texto mantém-se na consola.

## Resolução de problemas {#trouble}

«Falha de ligação» depois de **A ligar...** durante bastante tempo
:   Nenhum `SABM` teve resposta; estão predefinidas dez tentativas. Verifique a frequência, o desvio, a velocidade, o indicativo com
    SSID e o PTT.

O emissor é comutado, mas não há resposta
:   Verifique no monitor se chega a descodificar a estação remota. Em caso afirmativo, a causa está geralmente no sinal emitido:
    sobremodulação, excursão demasiado pequena ou TXDELAY demasiado curto.

«Ocupado»
:   A estação remota recusou o `SABM` com `DM`, por exemplo porque nenhum canal está livre ou o SSID não é servido.

Não há nenhum canal de rádio em **Canais**
:   Nenhum dispositivo está pronto. Um clique no símbolo da antena abre a página **Dispositivos**.

Abre-se **Definir destino UI** em vez de **Ligar**
:   Na barra de canais está escolhido o monitor. Mude para um canal livre.
