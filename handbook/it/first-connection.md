Questa pagina mostra una sequenza completa: connessione a un digipeater, comando, disconnessione. Nell’esempio `DL1ABC` chiama il digipeater
`DB0XYZ`.

## Requisiti {#before}

- un nominativo proprio in **Strumenti › Impostazioni › Generale**,
- un dispositivo funzionante in **Strumenti › Impostazioni › Dispositivi**.

L’icona dell’antenna a destra nella barra dei menu ha un punto verde quando tutti i dispositivi sono pronti. Se il punto è rosso, il tooltip
indica il dispositivo interessato e la causa.

## Connessione {#connect}

1. Scegli un canale libero nella barra dei canali.
2. Scegli **Connessione › Connetti** oppure **Connetti** nella barra dei comandi.
3. Inserisci in **Stazione** il nominativo: `DB0XYZ`.
4. Scegli in **Nominativo proprio** nominativo e SSID.
5. Scegli in **Canali** il canale radio.
6. Fai clic su **OK**.

![La finestra di dialogo «Connetti» con la stazione DB0XYZ](scene:connect)

Paxon trasmette `SABM`, la barra di stato mostra **Connessione...**. Con l’`UA` della stazione remota la connessione è stabilita:

```
DL1ABC: Connesso a DB0XYZ
```

::: tip
I digipeater del percorso si scrivono dopo la destinazione: `DB0XYZ DB0ABC` chiama `DB0XYZ` tramite `DB0ABC`, vedi
[Stazione e percorso](page:connecting#path).
:::

## Comandi alla stazione remota {#command}

Il testo digitato nell’area di input sotto la console parte con `Invio`. I comandi disponibili dipendono dal software della stazione remota;
con la maggior parte dei digipeater `h` fornisce un riepilogo e `mh` le ultime stazioni ascoltate.

![Connesso a DB0XYZ, il comando mh e la sua risposta](scene:main-connected)

Nella console il testo inviato è rosso, quello ricevuto blu. I frame corrispondenti, con conferme e ripetizioni, sono nel
[monitor](page:monitor).

## Disconnessione {#disconnect}

**Connessione › Disconnetti** o **Disconnetti** nella barra dei comandi trasmette `DISC`. Dopo la conferma la console riporta:

```
DL1ABC: Disconnesso da DB0XYZ
```

La maggior parte dei digipeater si disconnette anche con il comando `q`. Il testo rimane nella console.

## Risoluzione dei problemi {#trouble}

«Errore di connessione» dopo un lungo **Connessione...**
:   A nessun `SABM` è arrivata risposta; i tentativi predefiniti sono dieci. Controlla frequenza, shift, velocità dati, nominativo con SSID e
    il PTT.

Il trasmettitore va in trasmissione, ma non arriva risposta
:   Controlla nel monitor se decodifichi la stazione remota. Se sì, di solito dipende dal segnale trasmesso: sovramodulazione, deviazione
    troppo bassa o TXDELAY troppo breve.

«Occupato»
:   La stazione remota ha rifiutato il `SABM` con `DM`, per esempio perché nessun canale è libero o l’SSID non è servito.

In **Canali** non c’è alcun canale radio
:   Nessun dispositivo è pronto. Un clic sull’icona dell’antenna apre la pagina **Dispositivi**.

Si apre **Imposta destinazione UI** invece di **Connetti**
:   Nella barra dei canali è selezionato il monitor. Passa a un canale libero.
