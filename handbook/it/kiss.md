In modo KISS il TNC si occupa di modem, HDLC e accesso al canale, il layer 2 gira in Paxon. Quasi tutti i TNC supportano KISS, anche quelli
incorporati in alcune radio.

::: since 4.0.4070
Il tipo di dispositivo si chiama `KISS seriale`; fino alla versione 4.0.4069 era `KISS`.
:::

Se per il TNC esiste un firmware 6PACK, è preferibile [6PACK](page:sixpack): il TNC segnala allora DCD e stato di trasmissione in tempo
reale, e Paxon riconosce se risponde.

## Dispositivi adatti {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC2 e cloni, per esempio TNC2C, TNC2H, PacComm Tiny-2, MFJ-1270 | commutazione con un [modello](page:kiss#kiss-mode) |
| Kantronics KPC-3, KPC-3 Plus, KPC-9612 | commutazione con `INTFACE KISS` e `RESET` |
| TNC3S e TNC31S | con software KISS; con due modem un dispositivo ciascuno, con la propria **Porta KISS** |
| SCS PTC-II, Tracker e DR-7800 | commutazione con `@K` |
| NinoTNC N9600A | sempre in modo KISS, 57600 baud via USB |
| Mobilinkd TNC3 e TNC4 | sempre in modo KISS, via USB |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | TNC incorporato, vedi [Kenwood](page:kiss#kenwood) |

Le indicazioni si basano sulla documentazione dei produttori; non tutti i dispositivi sono stati provati con Paxon NT.

## Requisiti {#needs}

- TNC con modo KISS, collegato alla radio,
- porta seriale o adattatore USB,
- il baud rate del terminale del TNC.

## Configurazione {#setup}

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `KISS seriale`.
2. Scegli [**Porta seriale**](page:devices#serial-ports) e **Baud rate**.
3. Se il TNC non si avvia in modo KISS, inserisci nella pagina **Modalità KISS** i comandi di commutazione, vedi sotto.
4. Fai clic su **OK** e poi su **Applica**.

## Passaggio al modo KISS {#kiss-mode}

All’apertura del dispositivo Paxon può inviare comandi all’interprete dei comandi del TNC, e di nuovo se il TNC vi ricade:

![La pagina «Modo KISS» con il modello per un TNC2](scene:kiss-mode)

1. Scegli un **Modello**, per esempio «TNC2 (TAPR)» o «TNC2 (TheFirmware)».
2. **Inserisci** ne riporta i comandi in **Righe prima dell’esercizio**. Si possono modificare e completare, un comando per riga.
3. **Esci da KISS alla chiusura** riporta alla fine il TNC nel modo precedente.

## Radio Kenwood {#kenwood}

TH-D72, TH-D74, TH-D75 e TM-D710 hanno un TNC incorporato che compare come porta seriale.

1. Crea un dispositivo `KISS seriale` con questa porta.
2. Scegli nella pagina **Modalità KISS** il modello della radio.
3. Imposta **Banda dati** e **Velocità radio (bit/s)** (1200 o 9600) e fai clic su **Inserisci**.
4. Fai clic su **OK** e poi su **Applica**.

La frequenza si imposta sulla radio, nella banda dati. I modelli sono stati preparati in base ai manuali Kenwood e non ancora provati con
gli apparati; i riscontri sono benvenuti.

::: since 4.0.4074
C’è un modello anche per il TNC incorporato del TS-2000. La banda dati e il TNC stesso si impostano sulla radio:

| Menu | Impostazione |
|---|---|
| 46 | banda dati: MAIN o SUB |
| 47 | velocità radio: 1200 o 9600, come nel modello |
| 55 | ON accende il TNC, il display mostra «PKT» |
| 56 | baud rate della presa COM, come **Baud rate** in Paxon |

Finché il menu 55 è su ON, nessun altro programma può comandare la radio tramite la presa COM.
:::

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Porta KISS** | porta radio nei TNC con più modem, altrimenti 0; un dispositivo per porta |
| **Checksum KISS** | protegge la linea seriale: un frame danneggiato lì viene scartato e ripetuto dal layer 2; il TNC deve supportare lo stesso metodo (SMACK, oppure RMNC come con FlexNet) |
| **TXDELAY** | ritardo dopo il comando del PTT in unità di 10 ms; 25 equivale a 250 ms |
| **Invia parametri al TNC** | trasferisce TXDELAY, persistenza e slottime al TNC; senza segno di spunta valgono i valori propri del TNC |
| **Handshake RTS/CTS** | controllo di flusso hardware, solo se il TNC lo supporta |

::: since 4.0.4065
**Il TNC segnala la fine della trasmissione (ACKMODE)** fa confermare al TNC ogni frame appena è stato trasmesso. T1 parte allora solo da
quel momento, anche se il TNC attende a lungo che il canale si liberi; senza ACKMODE Paxon lo stima dalla lunghezza e dalla velocità
radio. Il TNC deve supportare ACKMODE, come il NinoTNC. Se le conferme non arrivano, Paxon torna a trasmettere senza ACKMODE. Non è
possibile insieme a un checksum KISS. La funzione non è ancora stata provata con un TNC.
:::

## Risoluzione dei problemi {#trouble}

«Errore» con il nome della porta
:   La porta manca, è occupata da un altro programma, oppure su Linux manca il [permesso](page:devices#serial-ports).

**Pronto**, ma nessuna ricezione
:   KISS non prevede alcun riscontro, quindi Paxon non può riconoscere un TNC muto. Controlla baud rate e modo KISS. Se la spia DCD del TNC
    non reagisce, dipende da squelch, livello audio o cavo.

Il trasmettitore non va in trasmissione
:   Controlla la linea PTT. Se la DCD è sempre attiva, il TNC non trasmette.
