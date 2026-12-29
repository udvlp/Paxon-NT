SRP (Serial Ring Protocol di DL1GJI, chiamato SRPM in (X)NET) gestisce più TNC, con in tutto fino a 16 porte radio, ad anello su una porta
seriale. L’accesso al canale è nei TNC, il layer 2 in Paxon. Per un singolo TNC la scelta più semplice è
[6PACK](page:sixpack) o [KISS](page:kiss).

## Dispositivi adatti {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC2, per esempio TNC2C e TNC2H | con TRKISS nell’EPROM; senza modifiche al massimo 19200 baud |
| TNC3, per esempio TNC3S | con TRKISS; una porta radio per modem |
| SCS PTC-IIpro e DR-7800 | commutazione con un modello, vedi sotto |

## Requisiti {#needs}

- lo stesso baud rate per tutti i TNC,
- cablaggio ad anello: TXD del computer all’RXD del primo TNC, il suo TXD al successivo, l’ultimo di nuovo al computer,
- porta seriale o adattatore USB.

## Configurazione {#setup}

1. Collega i TNC ad anello secondo il loro manuale.
2. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `SRP`.
3. Scegli **Porta seriale** e **Baud rate**; il valore predefinito è 19200 baud.
4. Inserisci la **Porta dell’anello**. Le porte radio sono numerate da 0 nell’ordine dell’anello.
5. Per ogni altra porta radio, anche per la seconda di un TNC3, crea un dispositivo sulla stessa porta seriale e fai clic su
   **Applica**. Baud rate e handshake RTS/CTS sono uguali per tutti i dispositivi su una porta seriale.

I TNC SCS vanno prima commutati: nella pagina **Modalità KISS** scegli il **Modello** e fai clic su **Inserisci**, solo per uno dei
dispositivi dell’anello. Paxon invia le righe finché l’anello non risponde; il dispositivo chiuso per ultimo lascia di nuovo il modo. Per i
TNC con TRKISS non è necessario.

Appena i TNC le comunicano, lo stato indica versione e baud rate del modem.

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Porta dell’anello** | porta radio nell’anello, da 0 |
| **TXDELAY**, **Persistenza**, **Slottime**, **TXTAIL** | vengono trasferiti al TNC per ogni porta radio |

## Risoluzione dei problemi {#trouble}

«Nessuna porta … nell’anello»
:   Il numero tra parentesi indica le porte radio presenti. Il conteggio inizia da 0.

«Il TNC non risponde»
:   L’anello è interrotto: controlla alimentazione e cablaggio di tutti i TNC e i loro baud rate.

«… occupata da un altro dispositivo con altre impostazioni»
:   I dispositivi sulla stessa porta seriale hanno baud rate diversi o un diverso handshake RTS/CTS.
