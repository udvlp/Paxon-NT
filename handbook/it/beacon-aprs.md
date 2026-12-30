I beacon vengono trasmessi come frame UI, una volta o periodicamente, come testo o come posizione APRS.

## Beacon di testo {#text}

1. Scegli **Connessione › Beacon** e nell’elenco dei beacon **Nuovo**.
2. Scegli in **Canale** il canale radio e sotto il nominativo.
3. Lascia il tipo su **Testo** e scrivi il testo.
4. **Invia** trasmette il beacon una volta.

**Destinazione e digipeater** contiene la destinazione, predefinita `BEACON`, seguita se occorre dal percorso di digipeater come per la
[connessione](page:connecting#path).

## Posizione APRS {#aprs}

In Europa l’APRS si usa prevalentemente su 144,800 MHz con AFSK a 1200 bit/s.

![Un beacon come posizione APRS](scene:beacon)

1. Scegli **Connessione › Beacon**, **Nuovo** e poi **Posizione APRS**.
2. Inserisci in **Posizione** il locator, per esempio `JO40IC`, o coordinate come `50.1100 8.6800`. Con il locator viene trasmesso solo il
   centro del quadrato, se la posizione esatta non deve essere pubblicata.
3. Scegli **Simbolo** e **Commento**.
4. Controlla l’anteprima del frame e fai clic su **Invia**.

Il percorso predefinito è `APRS WIDE2-1`, cioè una ripetizione da parte di un digipeater. Per stazioni mobili e portatili di bassa potenza è
usuale `APRS WIDE1-1 WIDE2-1`. Percorsi più lunghi caricano inutilmente il canale.

Per l’APRS usa un SSID diverso da quello delle connessioni.

## Trasmissione periodica {#repeat}

**Ripeti ogni** stabilisce l’intervallo, da 1 a 1440 minuti. Per le stazioni fisse sono adeguati 30 minuti, per i beacon di testo piuttosto di
più.

Un’icona a destra nella barra dei menu indica che ci sono beacon attivi. L’elenco in **Connessione › Beacon** contiene tutti i beacon
periodici con l’ultima e la prossima trasmissione. La casella attiva e disattiva un beacon; con **Nuovo**, **Modifica** ed **Elimina** si
gestiscono le voci.

I beacon terminano con il programma; se Paxon continua senza finestra [in background](page:connecting#quit), anch’essi continuano a essere
trasmessi. **Invia anche dopo un riavvio** li riprende al prossimo avvio. In entrambi i casi il trasmettitore lavora senza sorveglianza.

Se con soundmodem, modem AATiS, 6PACK, TNC7multi o PR430 un beacon attende per più di un minuto che il canale si liberi, quella trasmissione viene
saltata.

## Variabili {#variables}

Testo e commento vengono valutati di nuovo a ogni trasmissione:

| Variabile | Valore |
|---|---|
| `%T`, `%D` | ora, data |
| `%C` | nominativo proprio |
| `%V`, `%U` | versione e tempo di attività di Paxon |
| `%(weather.txt)` | prima riga del file `weather.txt` nella cartella `Beacons` accanto al file delle impostazioni |
| `%%` | segno di percentuale |

::: since 4.0.4069
| Variabile | Valore |
|---|---|
| `%M` | nominativi con posta in attesa nella BBS integrata, altrimenti `none` |
:::

Se il file manca o la sua prima riga è vuota, la trasmissione viene saltata; l’elenco ne mostra il motivo.

## Ricevere l’APRS {#others}

Il [monitor](page:monitor) decodifica i frame APRS:

- posizioni con locator, rotta e quota, anche con i decimali aggiuntivi di `!DAO!`,
- potenza, antenna e portata (`PHG`, `RNG`),
- stato e apparato delle stazioni Mic-E, frasi NMEA grezze dei ricevitori GPS,
- oggetti, messaggi, meteo e telemetria, quest’ultima con i valori così come trasmessi.

Non c’è una rappresentazione su mappa; per questo si può usare un [programma APRS tramite Paxon](page:other-programs).

::: more
I frame UI a mano si trasmettono dal monitor: con il monitor selezionato, **Connetti** imposta destinazione e percorso.
:::
