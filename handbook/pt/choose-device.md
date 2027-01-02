No Paxon, um *dispositivo* é um acesso a um canal de rádio ou a uma estação remota na rede: placa de som, TNC, rádio-modem, outro programa
ou um percurso IP. Cada tipo de dispositivo tem uma página própria com requisitos, hardware adequado e parâmetros.

## Configurações habituais {#easy}

*Transcetor sem TNC*
:   [Soundmodem](page:soundmodem). Em transcetores com placa de som USB basta o cabo USB; nos restantes é necessária uma interface com
    comando de PTT.

*TNC já existente*
:   [6PACK](page:sixpack), se existir firmware para isso; caso contrário, [KISS](page:kiss). A camada 2 funciona então no Paxon.

*Nenhum digipeater ao alcance do rádio*
:   [AXUDP](page:axudp) pela Internet ou pela HAMNET. O operador do digipeater tem de registar o percurso do seu lado.

## Hardware e tipo de dispositivo {#have}

O tipo de dispositivo escolhe-se em **Ferramentas › Definições › Dispositivos** com **Adicionar**.

::: since 4.0.4070
Para cada tipo de dispositivo, a caixa de diálogo indica a que hardware ou programas se destina e o que exige.
:::

| Hardware ou lado remoto | Tipo de dispositivo |
|---|---|
| Transcetor com placa de som USB ou interface de placa de som | `Soundmodem`, ver [Soundmodem](page:soundmodem) |
| TNC com 6PACK, isolado ou em anel | `6PACK`, ver [6PACK](page:sixpack) |
| TNC2, TNC3, NinoTNC, Mobilinkd e outros TNC com KISS | `KISS série`, ver [TNC KISS](page:kiss) |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | `KISS série`, ver [Kenwood](page:kiss#kenwood) |
| Digipeater pela Internet ou pela HAMNET | `AXUDP`, ver [AXUDP](page:axudp) |
| Utilizadores de qualquer endereço, no seu próprio digipeater | `AXUDP acesso de utilizadores`, ver [AXUDP acesso de utilizadores](page:axudp-users) |
| TNC2 ou TNC3 com hostmode WA8DED | `Hostmode`, ver [TNC em hostmode](page:hostmode) |
| Modem PACTOR da SCS: DR-9400, DR-7x00, PTC-II | `SCS PACTOR/PR`, ver [PACTOR com modems SCS](page:pactor) |
| Modem USB AS296 ou AS607 da AATiS | `AATiS`, ver [Modems AATiS](page:aatis) |
| PR430, Quansheng UV-K5 V3 com Paxon-Modem | `PR430`, ver [PR430 e UV-K5 V3](page:pr430) |
| TNC7multi na posição para FlexNet | `TNC7multi`, ver [TNC7multi](page:tnc7multi) |
| Dire Wolf e outros programas com KISS sobre TCP | `KISS sobre TCP`, ver [KISS sobre TCP](page:direwolf) |
| Programas com interface AGWPE | `AGWPE`, ver [AGWPE](page:agwpe) |
| FlexNet32 no Windows | `PC/FlexNet`, ver [PC/FlexNet](page:flexnet) |
| Lado remoto que só suporta AXIP | `AXIP`, ver [AXIP](page:axip) |
| Anel de TNC com TRKISS | `SRP`, ver [Anel SRP](page:srp) |
| TNC4e na rede | `IPKISS`, ver [IPKISS](page:ipkiss) |

Se um TNC suportar vários modos, é preferível o 6PACK ao KISS e o KISS ao hostmode. Com 6PACK, o TNC comunica a DCD e o estado de emissão
em tempo real. Só com 6PACK e KISS estão disponíveis todos os parâmetros AX.25, o AX.25 2.2 e a apresentação completa no monitor e no
inspetor da ligação.

## Vários dispositivos {#several}

Podem funcionar em simultâneo até 32 dispositivos. O canal de rádio escolhe-se ao estabelecer a ligação. O que vários dispositivos podem
partilhar está em [Gerir dispositivos](page:devices#several).
