O soundmodem modula e desmodula por software através de uma placa de som. O HDLC, o acesso ao canal e a camada 2 funcionam no Paxon; não é
necessário nem um TNC nem outro programa.

| Modo | Modulação | Utilização |
|---|---|---|
| 1200 bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 bit/s | FSK segundo G3RUH | 70 cm |

::: since 4.0.4070
Em HF junta-se o [Robust Packet](page:soundmodem#robust-packet) a 200 ou 600 bit/s. Substitui o AFSK a 300 bit/s: um soundmodem assim
configurado continua a funcionar com R300.
:::

## Requisitos {#needs}

- *Transcetor com placa de som USB*: cabo USB.
- *Outros rádios*: interface com placa de som USB e circuito de PTT, por exemplo Digirig ou SignaLink USB, com cabo adequado.

A 1200 bit/s bastam as tomadas de altifalante e de microfone. 9600 bit/s exigem uma tomada de dados com acesso direto ao discriminador e
ao modulador, sem de-ênfase nem pré-ênfase, e uma placa de som com uma taxa de amostragem de, pelo menos, 38400 Hz.

![Áudio nos dois sentidos e linha de PTT](drawing:sound-card)

## Aparelhos adequados {#hardware}

| Aparelho | **PTT** |
|---|---|
| Icom IC-705, IC-7300, IC-9700 | `CI-V` pelo cabo USB |
| Yaesu FT-991A, Kenwood TS-590SG e outros com placa de som USB | `RTS` ou `DTR`, consoante o ajuste no menu do transcetor |
| SignaLink USB | **nenhum** (VOX na interface) |
| Digirig Mobile | `RTS` |
| AIOC para portáteis da Baofeng, Quansheng e semelhantes | `CM108` |
| Série DRA e RA-35 da Masters Communications | `CM108` |

Estas indicações baseiam-se na documentação dos fabricantes; nem todos os aparelhos foram experimentados com o Paxon NT.

## Configurar {#setup}

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `Soundmodem`.
2. Em **Entrada (gravação)** e **Saída (reprodução)**, escolha a placa de som da interface e não o dispositivo predefinido do sistema; caso
   contrário, também os sons do sistema vão para o ar.
3. Escolha o **Modo**.
4. Escolha em **PTT** a comutação do emissor.
5. Clique em **OK** e depois em **Aplicar**.

![As propriedades do soundmodem](scene:soundmodem)

## PTT {#ptt}

| **PTT** | Comutação |
|---|---|
| **nenhum** | VOX na interface ou no rádio |
| `RTS`, `DTR` | linha de controlo de uma porta série, escolhida em **Porta PTT** |
| `CM108` | pino GPIO de um chip de som USB da família CM108; é habitual o **GPIO** 3 |
| `CI-V` | comando CAT para transcetores Icom; endereço e velocidade tal como ajustados no transcetor |

O CI-V foi experimentado com o IC-9700.

## Nível de receção {#receive-level}

A página **Receção** das propriedades mostra o nível e as estatísticas do desmodulador em funcionamento:

![A receção está bem ajustada](scene:soundmodem-reception)

**Nível de gravação** avalia o nível («demasiado baixo», «bom», «saturado»); por baixo consta se o canal está livre ou ocupado e quantas
tramas foram recebidas, corrigidas por FEC e danificadas. A lista de dispositivos mostra-o de forma abreviada.

1. Abra completamente o squelch. O Paxon obtém a DCD do desmodulador, não do squelch.
2. Ajuste o nível de gravação de modo que **Última trama** mostre -20 a -6 dB e **Nível de gravação** «bom».

Se **Tramas danificadas** crescer muito em relação a **Tramas recebidas**, a entrada está saturada, o nível é demasiado baixo ou o sinal
é demasiado fraco.

## Waterfall {#waterfall}

::: since 4.0.4070
**Ver › Waterfall** mostra o espetro da gravação ao longo do tempo, dez linhas por segundo, a mais recente em cima:

![Pacotes de três estações, a do meio está 90 Hz acima](scene:waterfall)

As linhas tracejadas marcam o lugar do sinal: com Robust Packet, as duas portadoras exteriores (1290 e 1710 Hz); com AFSK, os dois tons.
Sintonize o transcetor de modo que os pacotes da estação remota fiquem entre elas. A 9600 bit/s não há linhas.

As cores adaptam-se ao ruído. Se a parte superior do espetro estiver sempre escura, é o filtro do transcetor que limita.
:::

::: since 4.0.4071
As emissões próprias, também os sinais de teste, aparecem sobre um fundo uniformemente escuro como uma estação forte, seja qual for o nível
de transmissão: o Paxon mostra o que entrega à placa de som, não o sinal do emissor. Com **Full duplex**, continua em vez disso a gravação.
:::

## Robust Packet {#robust-packet}

::: since 4.0.4070
O Robust Packet (RPR) da SCS transmite AX.25 em HF em pacotes com correção de erros própria: oito portadoras de 50 Bd cada uma entre 1290 e
1710 Hz, código convolucional e entrelaçamento sobre todo o pacote. O Paxon descodifica os pacotes fracos de forma iterativa (turbo) e segue
a fase de cada portadora ao longo de todos os símbolos. Assim, com ruído, basta uma relação sinal/ruído de cerca de −8,5 dB (em 3 kHz) para
R300 e de −3 dB para R600. A camada 2 continua a ser AX.25.

| **Modo** | Líquido | Beacons, APRS e outras tramas UI |
|---|---|---|
| `Robust Packet R300` | 200 bit/s | saem com R300 |
| `Robust Packet R600` | 600 bit/s | saem com R600 |

- São sempre recebidas as duas velocidades.
- As ligações começam com R300. Depois, em cada pacote, cada estação recomenda à outra a velocidade que a sua receção permite; se faltar uma
  resposta, continua-se com R300. Com ruído, o Paxon recomenda R600 a partir de uma relação sinal/ruído de cerca de −1 dB.
- As tramas de uma ligação partilham um pacote: até oito, com um máximo de 300 bytes em R300 e de 560 em R600.
- **Correção de erros** e **Realce 2200 Hz** não se aplicam aqui.
- As duas estações usam a mesma banda lateral, habitualmente USB. O centro do sinal fica 1500 Hz acima da frequência da portadora indicada
  no mostrador; o recetor compensa uma diferença de frequência até 180 Hz. O [waterfall](page:soundmodem#waterfall) ajuda a sintonizar.
- A potência média fica 3,5 dB abaixo da potência de pico (PEP): 100 W PEP são em média 45 W. Escolha um nível em que o ALC não atue.

Com R300, um pacote dura até 13 segundos. Reduza **Maxframe (1-7)** para 2 ou 3 na página [**AX.25**](page:ax25#page).

O processo foi experimentado em HF com o WinRPR do outro lado, mas ainda não com modems da SCS.
:::

## Nível de transmissão e desvio {#transmit-level}

Em FM, o nível de transmissão determina o desvio. Os valores de referência são 3 a 3,5 kHz com AFSK a 1200 bit/s em canais de 25 kHz e
cerca de 3 kHz a 9600 bit/s; em canais de 12,5 kHz, correspondentemente menos. Um desvio demasiado grande leva a limitação no modulador
e a distorção na estação remota.

Sem meios de medição, comece com **Nível de transmissão** 50 e baixe o nível até ao ponto em que a estação remota ainda confirma
sem erros; depois suba-o um pouco. Em SSB em HF, o ALC não pode atuar.

O compressor, a redução de ruído e os melhoramentos de som no rádio e no sistema operativo têm de estar desligados.

::: since 4.0.4074
Um **Nível de transmissão** alterado tem efeito a partir de **Aplicar**, mesmo num sinal de teste em curso e sem interromper as ligações
existentes.
:::

## Nível dos dois tons {#emphasis}

A 1200 bit/s pela tomada de microfone, o filtro de alguns rádios atenua o tom de 2200 Hz mais do que o de 1200 Hz. Na receção, o Paxon
compensa-o por si; os modems mais antigos, como os que têm o TCM3105, descodificam mal estes sinais. **Realce 2200 Hz** contraria-o na
emissão, de -12 a 12 dB; um valor negativo atenua os 2200 Hz. O mais forte dos dois tons mantém o **Nível de transmissão**, o outro baixa.

1. Com **Calibrar**, envie primeiro `Mark` (1200 Hz), depois `Space` (2200 Hz) e compare o desvio.
2. Ajuste **Realce 2200 Hz** de modo que seja aproximadamente igual nos dois.
3. Em seguida, ajuste de novo o **Nível de transmissão**.

## Sinais de teste {#test-signals}

**Calibrar**, na lista de dispositivos, envia o sinal escolhido durante um minuto ou até **Terminar**:

- 1200 bit/s: `Mark`, `Space` ou a alternância entre os dois,
- 9600 bit/s: tom alternado ou teste de erros de bit. Os erros de bit são contados por uma estação remota com o Paxon NT na página
  **Receção**.

::: since 4.0.4070
Com Robust Packet, o tom alternado envia as oito portadoras com a mesma modulação dos pacotes, para ajustar o ALC.
:::

## Outros parâmetros {#settings}

| Definição | Significado |
|---|---|
| **Correção de erros** | FEC das tramas enviadas. **nenhuma**: AX.25 puro. `FX.25`: bytes de verificação Reed-Solomon, que os recetores mais antigos ignoram. `IL2P`: só descodificável por estações IL2P, com ou sem CRC. Na receção são sempre aceites os três. |
| **Canal** | canal esquerdo ou direito da placa de som |
| **TXDELAY** | tempo entre a comutação e a primeira trama, em unidades de 10 ms; 30 são 300 ms |
| **Persistência**, **Slottime** | acesso ao canal por p-persistência; slottime em unidades de 10 ms |

## Vários soundmodems numa placa de som {#shared}

*Dois rádios*
:   Um no **Canal** esquerdo, outro no direito, cada um com o seu PTT, por exemplo `RTS` e `DTR` da mesma porta série.

*1200 e 9600 bit/s num rádio*
:   Escolha para ambos os mesmos dispositivos de áudio, os mesmos canais e o mesmo PTT. Esperam então um pelo outro; enquanto um emite, o
    outro não emite nem recebe.

## Resolução de problemas {#trouble}

«Dispositivo de som … não encontrado»
:   A interface falta ou ficou com outro nome depois de mudar de tomada. Escolha-a de novo.

Sem nível de receção
:   Entrada errada, ou o sistema operativo nega o acesso ao microfone. A permissão está no macOS em «Privacidade e segurança», no Windows em
    «Privacidade e segurança».

O emissor não é comutado
:   Verifique o tipo de **PTT** e a porta. No Linux, `CM108` exige permissão de escrita em `/dev/hidraw*`, uma porta série o grupo
    [`dialout`](page:devices#serial-ports).

O emissor é comutado, a estação remota não responde
:   Na maioria das vezes, o desvio é demasiado grande ou o TXDELAY demasiado curto. Baixe o **Nível de transmissão** e aumente o
    **TXDELAY**.
