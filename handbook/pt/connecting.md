Várias ligações, caminhos por digipeaters, escolha do canal de rádio e do SSID, e o comportamento ao sair.

## Canais {#channels}

Cada ligação ocupa um *canal* da barra por baixo da área de entrada. `F1` a `F10` escolhem os canais 1 a 10, com `Shift` 11 a 20, com
`Ctrl` 21 a 30.

Uma folha amarela assinala texto por ler. O texto de um canal mantém-se depois do fim da ligação.

Estão predefinidos oito canais, são possíveis 40: **Ferramentas › Definições › Geral**, campo **Canais**. **Linhas** define quanto texto
é guardado por canal.

## Estação e caminho {#path}

Na caixa de diálogo **Ligar**, em **Estação** vem primeiro o destino e a seguir o caminho dos digipeaters:

| Entrada | Significado |
|---|---|
| `DB0XYZ` | direto |
| `DB0ABC DB0XYZ` | `DB0ABC` através de `DB0XYZ` |
| `DL2ABC-7 DB0XYZ DB0ABC` | através de `DB0XYZ`, depois `DB0ABC` |

Os digipeaters estão pela ordem em que a trama os percorre. São permitidos até oito; entre eles pode estar `via`.

![Um caminho por um digipeater e outro pela rede dos digipeaters](drawing:path)

No digipeating pelo caminho, a confirmação é de ponta a ponta: se uma trama se perder num troço, o remetente repete-a por todo o caminho.
Os digipeaters com função de rede (FlexNet, NET/ROM, (X)NET, BPQ) protegem cada troço individualmente. Nesse caso, ligue-se ao digipeater
mais próximo e continue a ligação com `c DB0ABC`.

A lista do campo contém as últimas estações chamadas, com o respetivo canal de rádio.

## Canal de rádio {#ports}

Em **Canais**, a caixa de diálogo lista todos os [dispositivos](page:devices) prontos. Neste manual chamam-se *canais de rádio*, para os
distinguir dos canais da barra. Com o teclado, escolhem-se com `F1` a `F12`.

![A caixa de diálogo «Ligar»](scene:connect)

## Indicativo próprio e SSID {#my-call}

**Indicativo próprio** contém todos os indicativos com os SSID autorizados. As ligações à mesma estação remota no mesmo canal de rádio só
se distinguem pelo indicativo próprio; por isso, o Paxon propõe um SSID livre.

## Terminar a ligação {#disconnect}

**Ligação › Desligar** envia `DISC` e espera pela confirmação (**A desligar...**). Escolher **Desligar** outra vez liberta o canal
imediatamente.

Se a estação remota deixar de responder, o Paxon comunica «Falha de ligação» ao esgotar as tentativas e liberta o canal. O número e a
duração mínima estão nos [parâmetros AX.25](page:ax25#page).

## Sair com ligações abertas {#quit}

**Continuar em segundo plano**
:   A janela é fechada, as ligações mantêm-se. Quando a abrir de novo, as consolas contêm também o texto recebido entretanto.

**Sair**
:   O programa termina e guarda o estado das ligações. No arranque seguinte continua-as, desde que a estação remota ainda não tenha
    desistido delas.

## Linha de comandos {#keys}

`Esc` abre uma linha de comandos: `c DB0XYZ` estabelece uma ligação, `d` termina-a. Todas as teclas estão em
[Teclas, ficheiros, linha de comandos](page:reference).
