Oltre ai frame, 6PACK trasmette in tempo reale anche la DCD e lo stato di trasmissione del TNC. L’accesso al canale è quindi controllato da
Paxon, e fino a sette TNC possono lavorare ad anello su una porta seriale. Paxon si comporta come il driver FlexNet `6pack.dll`.

## Dispositivi adatti {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC2, per esempio TNC2C e TNC2H | con l’EPROM `6pack.bin` del gruppo FlexNet |
| TNC3S | con firmware 6PACK; i due modem sono due dispositivi in Paxon. Provato in questa forma. |
| Quansheng UV-K5 V3 | con firmware 6PACK; con [`PR430`](page:pr430#uv-k5) Paxon controlla anche la frequenza |

Per il PR430 c’è un [tipo di dispositivo proprio](page:pr430).

## Requisiti {#needs}

- uno o più TNC con firmware 6PACK,
- porta seriale o adattatore USB,
- lo stesso baud rate per tutti i TNC.

Un singolo TNC si collega come al solito. Nell’*anello* il TXD del computer va all’RXD del primo TNC, il suo TXD al successivo e l’ultimo
torna al computer; i dettagli sono nel manuale dei TNC.

## Configurazione {#setup}

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `6PACK`.
2. Scegli **Porta seriale** e **Baud rate**.
3. Inserisci il **Numero TNC**: 0 per il primo o unico TNC.
4. Fai clic su **OK**.
5. Per ogni altro TNC crea un dispositivo con la stessa porta seriale, lo stesso baud rate e il numero successivo.
6. Fai clic su **Applica**.

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Numero TNC** | posizione nell’anello, da 0 a 6 |
| **TXDELAY** | ritardo dopo il comando del PTT in unità di 10 ms; 15 equivale a 150 ms |
| **Persistenza**, **Slottime** | accesso al canale con p-persistence, di solito 63 e 10 (100 ms) |
| **Full duplex** | trasmette senza tener conto della DCD; solo con frequenze di trasmissione e ricezione separate |

## Calibrazione {#calibrate}

**Calibra** in **Strumenti › Impostazioni › Dispositivi** fa trasmettere al TNC un segnale di prova per regolare la deviazione: quattro
trasmissioni di circa 15 secondi ciascuna entro un minuto, terminate in anticipo con **Interrompi**.

::: tip
Usa un carico fittizio o una frequenza libera.
:::

## Verifica {#check}

A differenza di KISS, durante l’inizializzazione i TNC rispondono. Lo stato **Pronto** conferma quindi anche che il TNC risponde.

## Risoluzione dei problemi {#trouble}

«Il TNC non risponde»
:   Controlla alimentazione, cablaggio, baud rate e firmware. Nell’anello basta un solo TNC guasto per interrompere la comunicazione con
    tutti.

«… occupata da un altro dispositivo con altre impostazioni»
:   I dispositivi sulla stessa porta seriale hanno baud rate diversi o un diverso handshake RTS/CTS.

La ricezione funziona, il trasmettitore non va in trasmissione
:   Il TNC segnala sempre la DCD. Con modem a semplice rilevamento della portante lo squelch deve essere chiuso.
