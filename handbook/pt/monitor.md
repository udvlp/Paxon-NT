O monitor mostra todas as tramas AX.25 enviadas e recebidas nos canais de rádio. Acompanha a operação na parte inferior da janela; `F12`
ou **Monitor** na barra de canais mostra-o em tamanho inteiro.

![O monitor e, por baixo, as estações ouvidas](scene:monitor)

## Estrutura de uma linha {#line}

```
[000: DL2ABC-7 > DB0ABC v DB0XYZ* I21^]
list paxon
```

| Parte | Significado |
|---|---|
| `000` | canal de rádio: `0` é o número do [dispositivo](page:devices#order), `00` a porta nele |
| `DL2ABC-7 > DB0ABC` | origem e destino |
| `v DB0XYZ*` | caminho dos digipeaters; `*` assinala os digipeaters que já repetiram a trama (bit H) |
| `I21` | tipo de trama com N(R) e N(S), aqui N(R) = 2 e N(S) = 1; em `RR`, `RNR`, `REJ` e `SREJ` só N(R) |
| `^` | Command/Response e Poll/Final, ver abaixo |

| Carácter | C/R | P/F |
|---|---|---|
| `^` | Command | 0 |
| `+` | Command | 1 (Poll) |
| `v` | Response | 0 |
| `-` | Response | 1 (Final) |

O conteúdo está a verde por baixo do cabeçalho. As tramas recebidas são azuis, as enviadas vermelhas.

## Tipos de trama {#types}

| Tipo | Função |
|---|---|
| `SABM`, `SABME` | estabelecimento da ligação com módulo 8 (AX.25 2.0) ou módulo 128 (AX.25 2.2) |
| `UA` | confirmação de `SABM`, `SABME` e `DISC` |
| `DM` | recusa do estabelecimento da ligação, ou não existe ligação |
| `DISC` | fim da ligação |
| `I` | trama de informação, numerada e sujeita a confirmação |
| `RR` | pronto a receber, confirma todas as tramas até N(R) - 1 |
| `RNR` | como `RR`, mas não pronto a receber |
| `REJ` | pede de novo todas as tramas a partir de N(R) |
| `SREJ` | pede de novo apenas a trama N(R) (AX.25 2.2) |
| `FRMR` | erro de protocolo |
| `XID`, `TEST` | negociação de parâmetros, teste do percurso |
| `UI` | datagrama sem ligação nem confirmação: beacons, APRS |

`REJ` frequentes e tramas I enviadas várias vezes com o mesmo N(S) indiciam erros de transmissão ou colisões. Se um `SABM` ficar sem
resposta, a estação remota não recebe o seu sinal, ou a resposta dela não chega até si.

As tramas com uma camada 3 que não seja texto estão assinaladas no fim, por exemplo com `NET/ROM`, `FLEXNET` ou `IP`. O que os nodes NET/ROM
e FlexNet comunicam entre si é apresentado de forma legível, as [tramas APRS](page:beacon-aprs#others) descodificadas.

## Filtros {#filter}

Em **Ferramentas › Definições › Monitor** é possível ocultar tipos de trama e conteúdos, por exemplo com **Estado** todas as tramas sem
dados úteis. O exemplo ao lado mostra o efeito.

**Só indicativos**
:   Tramas de ou para estes indicativos, separados por espaços. `DG1*` representa todos os indicativos que começam assim; sem SSID,
    são abrangidos todos os SSID.

**Só canal**
:   Tramas de um canal de rádio. **Todos os canais** anula a restrição.

Um filtro ativo consta da barra de estado do monitor.

## Gravação {#record}

**Ficheiro › Gravar o monitor** escreve todas as tramas, sem filtro e com a hora, num ficheiro (pcapng) para o
[Wireshark](https://www.wireshark.org/). O mesmo comando termina a gravação.

O texto apresentado é guardado com **Ficheiro › Guardar** quando o monitor está escolhido.

::: warning
As gravações contêm também o tráfego de outras estações. Entregue-as apenas de forma seletiva, por exemplo a um sysop para procurar um
erro.
:::
