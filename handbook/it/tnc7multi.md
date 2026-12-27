::: since 4.0.4062
Nella posizione per FlexNet, il TNC7multi di IfD Güttner parla un protocollo proprio. Paxon vi gestisce il layer 2 e l’accesso al canale e
imposta il modem del TNC, senza il driver `TncLink.dll` e su ogni sistema.
:::

## Dispositivi adatti {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC7multi | 1200 baud AFSK e 9600 baud FSK, con un modem aggiuntivo fino a 115200 baud; USB e RS232 |

Questo tipo di dispositivo è scritto sulla base del driver del produttore e non è ancora stato provato con il TNC; i riscontri sono benvenuti.
Nelle posizioni `1k2`, `9k6` e da `3` a `7` il TNC7multi lavora in [KISS](page:kiss) con il checksum SMACK, nella posizione `2` in
[hostmode](page:hostmode).

## Requisiti {#needs}

- commutatore del TNC in posizione `1`,
- cavo USB o porta seriale,
- oltre 9600 baud, un modem aggiuntivo e TOS 1.16 o successivo.

## Configurazione {#setup}

![Le proprietà di un TNC7multi](scene:tnc7multi)

1. Metti il commutatore del TNC su `1`.
2. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `TNC7multi`.
3. Scegli [**Porta seriale**](page:devices#serial-ports) e **Baud rate**, vedi sotto.
4. Scegli la **Velocità radio (bit/s)** e inserisci la **Modulazione (mVpp)** richiesta dal tuo ricetrasmettitore.
5. Fai clic su **OK** e poi su **Applica**.

| Collegamento | Baud rate di fabbrica |
|---|---|
| USB, TOS 1.22 | 460800 |
| USB, TOS precedente | 115200 |
| RS232 | 38400 |

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Baud rate** | tra computer e TNC; almeno il quadruplo della velocità radio |
| **Velocità radio (bit/s)** | 1200 è AFSK, 9600 FSK; velocità superiori richiedono il modem aggiuntivo |
| **Modulazione (mVpp)** | tensione di uscita del modem, da 100 a 2200 mV; determina la deviazione |
| **TxFIR (0-15)** | numero del filtro di trasmissione; il valore predefinito è 0 |
| **TXDELAY** | tempo dopo il passaggio in trasmissione in unità di 10 ms, al massimo 51 |
| **RxMuteD (ms)** | silenzia il ricevitore dopo la trasmissione; un valore più alto aiuta se il ricetrasmettitore produce disturbi dopo la commutazione |
| **Full duplex** | trasmette senza attendere che il canale sia libero |

Paxon trasferisce le impostazioni all’apertura della porta e di nuovo quando il TNC non le ha più dopo l’accensione. Il LED CON si accende in
ricezione, STA in trasmissione.

## Risoluzione dei problemi {#trouble}

«Il TNC non risponde»
:   Il commutatore non è su `1` oppure il **Baud rate** non è quello del collegamento.

«Errore» con il nome della porta
:   La porta manca, è occupata da un altro programma, oppure su Linux manca il [permesso](page:devices#serial-ports).

Il ricetrasmettitore non trasmette anche se il LED PTT si accende
:   Controlla la linea PTT e riduci la modulazione; con una tensione troppo alta alcuni ricetrasmettitori non trasmettono.
