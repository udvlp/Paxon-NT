Font, colori, suoni e notifiche valgono per la finestra e sono indipendenti da dispositivi e connessioni.

## Font e colori {#display}

**Strumenti › Impostazioni › Schermo**:

![La pagina «Schermo» delle impostazioni](scene:display)

**Dimensione font**
:   Dal 75 al 300 per cento per console, area di input e monitor, anche con `Ctrl` e `+` o `-`.

**Font moderno**
:   Font scalabile; senza segno di spunta il font bitmap di Paxon 3.

**Aspetto**
:   **Chiaro**, **Scuro** o **Come il sistema**.

I colori si impostano separatamente per **Output**, **Input** e **Monitor**, **Anteprima** mostra il risultato. **Colori predefiniti**
ripristina i valori predefiniti.

## Barra dei comandi {#toolbar}

**Visualizza › Barra dei comandi** stabilisce le etichette: **Testo a destra**, **Testo in basso** o **Solo icone**.

## Suoni {#sounds}

**Strumenti › Impostazioni › Suoni**:

![La pagina «Suoni» delle impostazioni](scene:sounds)

1. Scegli in **Evento** l’occasione, per esempio «Connessione: Stabilita (in entrata)».
2. Scegli il **Suono**: **nessuno**, **Altoparlante PC** o **File WAV**.

L’assegnazione di tutti i suoni forma uno **Schema**, che si può salvare e scambiare con **Salva** e **Carica**. I suoni specifici per
stazione sono nel [database delle stazioni](page:stations#own).

## Notifiche {#notifications}

**Paxon in secondo piano** nella stessa pagina attiva per ogni evento una notifica del sistema operativo: connessioni, disconnessioni, errori
di connessione, `//ring`, testo ricevuto e trasferimenti di file. È predefinita per le connessioni in entrata e per `//ring`. Un clic sulla
notifica mostra il canale.

Su Linux serve il demone di notifica del desktop; macOS chiede una volta se Paxon può mostrare notifiche.

Non compare alcuna notifica
:   Controlla nelle impostazioni di sistema l’autorizzazione per Paxon e la modalità «Non disturbare».

## Lettori di schermo {#screen-reader}

::: since 4.0.4070
La finestra e tutti i dialoghi si possono leggere e usare con un lettore di schermo: tramite AT-SPI su Linux, con VoiceOver su macOS,
tramite UI Automation su Windows, per esempio con NVDA o l’Assistente vocale. Finché Paxon è in primo piano viene letto il nuovo testo
del canale mostrato, ma non il monitor. In Paxon non c’è nulla da attivare. Nel browser non funziona.
:::
