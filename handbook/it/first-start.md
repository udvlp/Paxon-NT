Al primo avvio si stabiliscono la lingua e la ricerca di aggiornamenti, poi il nominativo e almeno un [dispositivo](page:choose-device).

## Lingua {#language}

Paxon adotta la lingua del sistema se è il tedesco o l’inglese, altrimenti chiede di sceglierne una tra sette: francese, inglese, italiano,
olandese, portoghese, spagnolo e tedesco. Si può cambiare in **Strumenti › Lingua**, senza riavvio. Paxon la usa anche per i suoi testi
alle stazioni, per esempio le risposte ai [comandi remoti](page:remote-commands); il [database delle stazioni](page:stations#general)
ne stabilisce un’altra per singole stazioni.
In Linux la locale `C` vale come inglese, anche se non ne è impostata nessuna.

## Ricerca di nuove versioni {#consent}

Con il tuo consenso Paxon chiede a GitHub la versione più recente a ogni avvio e poi ogni ora. Vengono trasmessi solo l’indirizzo IP e la
versione del programma. Senza consenso Paxon chiede solo quando scegli **Info › Cerca aggiornamenti**; la scelta si cambia in
**Strumenti › Impostazioni › Avanzate**.

::: since 4.0.4066
La domanda appare al primo avvio in una fascia sopra la console, finché non rispondi con **Sì** o **No**.

![La domanda per il consenso](scene:update-question)
:::

## Nominativi propri {#callsign}

1. Scegli **Strumenti › Impostazioni**, pagina **Generale**.
2. In **Nominativi propri** fai clic su **Aggiungi**.
3. Inserisci in **Nominativo** il nominativo senza SSID, per esempio `DL1ABC`.
4. Seleziona in **SSIDs** gli SSID che Paxon può usare.
5. Conferma con **OK**, poi conferma anche le impostazioni.

![Il nominativo proprio con tre SSID](scene:own-callsign)

Paxon chiama con questi nominativi e accetta le connessioni dirette a essi.

## SSID {#ssid}

L’SSID (da 0 a 15) fa parte dell’indirizzo AX.25 e distingue più stazioni con lo stesso nominativo. `DL1ABC` e `DL1ABC-0` sono lo stesso
indirizzo.

Una connessione è identificata da canale radio, nominativo di origine e nominativo di destinazione. Per più connessioni contemporanee con la
stessa stazione remota servono quindi SSID propri diversi. Se sullo stesso canale altri programmi lavorano con il tuo nominativo, per
esempio per l’APRS, anche a loro serve un SSID proprio.
