In Paxon un *dispositivo* è un accesso a un canale radio o a una stazione remota in rete: scheda audio, TNC, modem radio, un altro programma
o un collegamento IP. Ogni tipo di dispositivo ha una pagina propria con requisiti, hardware adatto e parametri.

## Configurazioni usuali {#easy}

*Ricetrasmettitore senza TNC*
:   [Soundmodem](page:soundmodem). Con i ricetrasmettitori dotati di scheda audio USB basta il cavo USB, altrimenti serve un’interfaccia con
    comando del PTT.

*TNC già presente*
:   [6PACK](page:sixpack), se esiste un firmware adatto, altrimenti [KISS](page:kiss). Il layer 2 gira allora in Paxon.

*Nessun digipeater a portata radio*
:   [AXUDP](page:axudp) via Internet o HAMNET. Il gestore del digipeater deve inserire il collegamento dalla sua parte.

## Hardware e tipo di dispositivo {#have}

Il tipo di dispositivo si sceglie in **Strumenti › Impostazioni › Dispositivi** con **Aggiungi**.

::: since 4.0.4070
Per ogni tipo di dispositivo la finestra di dialogo indica a quale hardware o a quali programmi è destinato e che cosa richiede.
:::

| Hardware o altro lato | Tipo di dispositivo |
|---|---|
| Ricetrasmettitore con scheda audio USB o interfaccia con scheda audio | `Soundmodem`, vedi [Soundmodem](page:soundmodem) |
| TNC con 6PACK, singolo o ad anello | `6PACK`, vedi [6PACK](page:sixpack) |
| TNC2, TNC3, NinoTNC, Mobilinkd e altri TNC con KISS | `KISS seriale`, vedi [TNC KISS](page:kiss) |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | `KISS seriale`, vedi [Kenwood](page:kiss#kenwood) |
| Digipeater via Internet o HAMNET | `AXUDP`, vedi [AXUDP](page:axudp) |
| Utenti da qualsiasi indirizzo, sul proprio digipeater | `AXUDP accesso utenti`, vedi [AXUDP accesso utenti](page:axudp-users) |
| TNC2 o TNC3 con hostmode WA8DED | `Hostmode`, vedi [TNC in hostmode](page:hostmode) |
| Modem PACTOR di SCS: DR-9400, DR-7x00, PTC-II | `SCS PACTOR/PR`, vedi [PACTOR con i modem SCS](page:pactor) |
| Modem USB AS296 o AS607 di AATiS | `AATiS`, vedi [Modem AATiS](page:aatis) |
| PR430, Quansheng UV-K5 V3 con Paxon-Modem | `PR430`, vedi [PR430 e UV-K5 V3](page:pr430) |
| TNC7multi nella posizione per FlexNet | `TNC7multi`, vedi [TNC7multi](page:tnc7multi) |
| Dire Wolf e altri programmi con KISS su TCP | `KISS su TCP`, vedi [KISS su TCP](page:direwolf) |
| Programmi con interfaccia AGWPE | `AGWPE`, vedi [AGWPE](page:agwpe) |
| FlexNet32 su Windows | `PC/FlexNet`, vedi [PC/FlexNet](page:flexnet) |
| Altro lato che supporta solo AXIP | `AXIP`, vedi [AXIP](page:axip) |
| Anello di TNC con TRKISS | `SRP`, vedi [Anello SRP](page:srp) |
| TNC4e in rete | `IPKISS`, vedi [IPKISS](page:ipkiss) |

Se un TNC supporta più modalità, 6PACK è preferibile a KISS e KISS all’hostmode. Con 6PACK il TNC segnala DCD e stato di trasmissione in
tempo reale. Solo con 6PACK e KISS sono disponibili tutti i parametri AX.25, AX.25 2.2 e la visualizzazione completa nel monitor e
nell’ispettore del collegamento.

## Più dispositivi {#several}

Possono funzionare contemporaneamente fino a 32 dispositivi. Il canale radio si sceglie al momento della connessione. Che cosa più
dispositivi possono condividere è indicato in [Gestione dei dispositivi](page:devices#several).
