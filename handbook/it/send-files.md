**File › Invia** trasferisce file e testi sul canale selezionato, con uno dei protocolli binari usuali o come testo semplice.

## Svolgimento {#steps}

1. Scegli il canale connesso e poi **File › Invia**.
2. Scegli a sinistra **File** e a destra il protocollo, poi **Avanti**.
3. Componi con **Aggiungi** l’elenco dei file. Sotto compaiono la dimensione e, se nota, la durata stimata: in base all’ultimo
   trasferimento su questa connessione, altrimenti alla velocità dati del canale radio (soundmodem, modem AATiS).
4. Fai clic su **Fine**; gli altri passi sono facoltativi.

![La finestra di invio con la scelta del protocollo](scene:send)

Più file vengono trasferiti uno dopo l’altro. L’avanzamento è nella [barra di stato](page:receive-files#progress), i file in attesa nella
**Coda** della stessa finestra. **Interrompi** nella barra dei comandi termina il trasferimento in corso.

I file si possono anche trascinare dal gestore dei file sulla console, su un canale della barra o sulla finestra di invio.

## Protocolli {#protocol}

Entrambi i lati devono supportare il protocollo:

| Protocollo | Caratteristiche | Diffusione |
|---|---|---|
| **Didadit** | checksum per blocco, ripresa dopo un’interruzione | Paxon e altri terminali più recenti |
| **YAPP** | checksum (YappC) e ripresa, se l’altro lato li supporta | BPQMail e molti programmi fuori dalla Germania |
| **AutoBin** | checksum alla fine, nessuna ripresa | quasi tutti i terminali tedeschi, DieBox, OpenBCM |
| **7Plus** | codifica in testo con correzione errori per i messaggi, vedi [7Plus](page:seven-plus) | BBS |
| **GoText** | testo che il destinatario salva come file | alcuni terminali |
| **Testo** | senza protocollo | ogni stazione remota |

## Ridurre le immagini {#picture}

A 1200 bit/s il throughput è nel migliore dei casi di poco più di 100 byte/s; una foto di 3 MB richiederebbe oltre sette ore.
**Riduci immagine** converte l’immagine scelta prima dell’invio. **Lato maggiore** e **Qualità** determinano il risultato; anteprima e durata
del trasferimento si aggiornano di conseguenza.

![Una foto viene ridotta prima dell’invio](scene:shrink-picture)

Il file originale resta invariato. **Incolla immagine** prende un’immagine dagli appunti.

## ZIP e divisione {#zip}

**Invia come ZIP se così è più piccolo** comprime ogni file per cui conviene. La stazione remota deve decomprimerlo.

**Dividi**, nel passo successivo, suddivide i file grandi, per esempio in parti da 10 kB (formato BinSplit). Dopo un’interruzione si devono
ripetere solo le parti mancanti. In ricezione Paxon riunisce da sé queste parti.

## Inviare testi {#text}

1. Scegli nel primo passo **Scrivi testo** invece di **File**.
2. Scrivi il testo o incollalo.
3. Per un messaggio a una BBS inserisci nel passo successivo in **Testo prima** il comando, per esempio `s dl2abc Hello`, e in **Testo dopo**
   il fine messaggio `^Z`.
4. Fai clic su **Fine**.

Entrambi i testi si possono salvare come **Modelli**. In essi `%n` sta per il nome del file, `%p` per il numero della parte e `%q` per il
numero delle parti.

Nell’ultimo passo i testi si possono [firmare con PGP](page:pgp#sign).

## Risoluzione dei problemi {#trouble}

Il trasferimento non inizia
:   L’altro lato non conosce il protocollo o ha disattivato la ricezione automatica.

**Fine** è grigio
:   Il canale non è connesso o non è stato scelto alcun file.
