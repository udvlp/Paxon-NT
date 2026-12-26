A janela principal durante uma ligação com `DB0XYZ`:

![A janela principal durante uma ligação com DB0XYZ](scene:main-connected#marks)

1. *Barra de menus*
2. *Computador e dispositivos*: o computador em que o Paxon trabalha e, ao lado, o símbolo da antena com o estado dos dispositivos
3. *Barra de comandos*
4. *Consola* do canal escolhido
5. *Área de entrada*
6. *Barra de canais*
7. *Monitor*: tramas enviadas e recebidas de todos os canais de rádio
8. *Barra de estado*: estado da ligação escolhida

A divisão entre consola, área de entrada e monitor altera-se com o rato.

## Consola {#console}

Cada canal tem a sua própria consola.

| Cor | Significado |
|---|---|
| Azul | texto recebido |
| Vermelho | texto enviado |
| Preto | mensagens de estado como «Ligado a DB0XYZ» |

Um ponto verde na margem assinala o início de uma ligação. `Ctrl` e `+` ou `-` alteram o tamanho da letra, `Ctrl` e `0` repõem-no.

## Área de entrada {#input}

`Enter` envia a linha em que está o cursor. As linhas enviadas mantêm-se e podem ser enviadas de novo com `Enter`. `Ctrl` e `Enter`
insere uma linha sem enviar.

## Barra de canais {#channels}

Cada canal acolhe uma ligação. Muda-se de canal com o rato ou com `F1` a `F10`. O símbolo mostra o estado:

- folha cinzenta: livre,
- folha branca: ligado, sem texto por ler,
- folha amarela: texto por ler.

O número de canais está em **Ferramentas › Definições › Geral**.

## Monitor {#monitor}

O monitor mostra as tramas enviadas a vermelho, as recebidas a azul e o respetivo conteúdo a verde:

```
[000: DB0XYZ > DL1ABC I23+]
```

Aqui, `DB0XYZ` envia a `DL1ABC`, no primeiro canal de rádio, uma trama I com N(R) = 2, N(S) = 3 e o bit Poll ativo. A notação completa
está em [Monitor](page:monitor#line).

`F12` ou **Monitor** na barra de canais mostra-o em tamanho inteiro, juntamente com as estações ouvidas.

## Barra de estado {#status}

Da esquerda para a direita:

| Campo | Significado |
|---|---|
| **Ligado** | estado do canal; caso contrário **Desligado**, **A ligar...** ou **A desligar...** |
| vazio | transferência ou gravação em curso |
| `DL1ABC` | indicativo próprio neste canal |
| `DB0XYZ` | estação remota |
| **Node** | tipo de estação reconhecido |
| `T0` | tentativas seguidas sem resposta (tries) |
| `U0` | tramas ainda não confirmadas |
| `F3` | T1 (FRACK) em segundos |
| `M7` | maxframe |
| vazio | estados como `busy`, `rbusy`, `reject` ou `polling` |

Se `T` crescer sem que `U` diminua, faltam as confirmações da estação remota. A evolução no tempo está no
[inspetor da ligação](page:ax25#inspector).

## Computador e dispositivos {#computer}

O nome à direita na barra de menus é o computador em que o Paxon trabalha; «local» significa o seu próprio. O símbolo da antena tem um
ponto verde quando todos os dispositivos estão prontos, caso contrário um vermelho. Um clique abre a lista de dispositivos.

::: more
Operação a partir de outro computador: [Divisão por dois computadores](page:remote-overview).
:::
