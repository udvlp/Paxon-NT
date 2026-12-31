Messaggi e problemi frequenti con le loro cause. Ciò che riguarda un singolo dispositivo si trova in fondo alla rispettiva pagina.

## Avvio del programma {#start}

«Paxon non riesce ad avviarsi (…)»
:   Tra parentesi è indicata la causa. **Apri il registro** mostra i messaggi precedenti, **Riprova** ripete l’avvio. Se nessuno dei due
    aiuta, crea un [pacchetto di diagnosi](page:backup#diagnosis) e [segnala l’errore](page:help#report).

«L’installazione di Paxon è incompleta: manca ….»
:   Alla finestra serve un secondo programma nella stessa cartella. Non è stato estratto o è stato spostato, oppure un antivirus l’ha
    rimosso. [Installa](page:install) di nuovo Paxon.

«La cartella dei dati … è già in uso»
:   Un altro Paxon usa la stessa cartella, per esempio nella sessione di un altro utente o con un secondo file delle impostazioni nella
    stessa cartella. Chiudilo, oppure metti il secondo [file delle impostazioni](page:reference#command-line) in una cartella propria.

«Su questo computer Paxon è già in esecuzione in una versione più recente»
:   Sul computer sono installate due versioni, per esempio una vecchia AppImage accanto a un pacchetto. Avvia la più recente o
    [aggiorna](page:updates) la meno recente.

Paxon si avvia senza le tue impostazioni
:   Il file delle impostazioni non era leggibile. Paxon l’ha messo da parte come `paxon.toml.broken` e parte dai valori predefiniti.
    Ripristina un [backup](page:backup#restore), oppure correggi il file e ridagli il suo nome mentre Paxon è chiuso.

## Connessione {#connecting}

**Connessione...** senza risultato
:   Il `SABM` resta senza risposta. Controlla nel [monitor](page:monitor) se ricevi la stazione remota, poi frequenza, shift, nominativo con
    SSID, PTT e deviazione.

«Errore di connessione. Disconnesso da …»
:   I tentativi sono esauriti, perché la stazione remota non ha più confermato.

«Occupato. Disconnesso da …»
:   La stazione remota ha rifiutato con `DM`: nessun canale libero, SSID sconosciuto o accesso bloccato.

«Nessun dispositivo disponibile.»
:   In **Strumenti › Impostazioni › Dispositivi** non è inserito alcun dispositivo, vedi [Scelta del dispositivo](page:choose-device).

«Tutti i canali sono occupati.»
:   Chiudi una connessione o aumenta in **Strumenti › Impostazioni › Generale** il numero dei **Canali**.

«Nessun SSID libero disponibile.»
:   Con tutti gli SSID abilitati esistono già connessioni verso questa stazione remota. Abilitane altri nel nominativo.

## Dispositivi {#devices}

La causa è indicata in **Strumenti › Impostazioni › Dispositivi** nella colonna **Stato**.

«Nessuna porta seriale indicata»
:   Scegli la porta seriale nelle **Proprietà**.

«COM3: …» o «/dev/ttyUSB0: …»
:   La porta non si può aprire; segue il messaggio del sistema operativo. O manca, o la occupa un altro programma (Windows: «Accesso
    negato»), oppure su Linux manca il [permesso](page:devices#serial-ports).

«Il TNC non risponde»
:   Controlla alimentazione, cavo, baud rate e se il tipo di dispositivo corrisponde al firmware del TNC.

«… occupata da un altro dispositivo con altre impostazioni»
:   Due dispositivi usano la stessa porta con baud rate diverso o con un diverso handshake RTS/CTS.

«Dispositivo audio … non trovato»
:   La scheda audio manca o ha un altro nome, vedi [Soundmodem](page:soundmodem#trouble).

«Nessuna stazione remota indicata», «Indirizzo … non trovato»
:   Controlla l’indirizzo del dispositivo [AXUDP](page:axudp#trouble).

«Il server non risponde (controlla utente e password)»
:   Il server [AGWPE](page:agwpe#trouble) non è in funzione o richiede un accesso.

«KISS su TCP» non diventa pronto
:   Dire Wolf non è in esecuzione, oppure il suo `KISSPORT` non corrisponde alla porta inserita, vedi [KISS su TCP](page:direwolf#trouble).

## Uso {#daily}

Le lettere accentate vengono visualizzate in modo errato
:   Cambia per la connessione **Connessione › Set di caratteri**, vedi [Set di caratteri](page:reading-writing#charset).

Il proprio testo compare due volte
:   La stazione remota trasmette un’eco. Disattiva **Connessione › Eco locale**.

Il monitor resta vuoto
:   Controlla il filtro nella sua barra di stato, poi squelch, livello e porta del dispositivo.

`//help` resta senza risposta
:   La stazione remota è classificata come BBS o digipeater. Imposta il suo tipo su **Terminale**, vedi [Stazioni](page:stations#general).

Un file non viene ricevuto
:   Vedi [Ricezione di file](page:receive-files#trouble).

Su Linux la finestra è troppo piccola o troppo grande
:   Con Wayland vale il fattore di scala dello schermo, con X11 la risoluzione dei font `Xft.dpi` del desktop (120 equivale a 125 %, 192 a
    200 %), senza di essa 100 %. La variabile d’ambiente `WINIT_X11_SCALE_FACTOR` stabilisce il fattore, per esempio `2`; con `randr` segue
    la dimensione dello schermo. `paxon.log` riporta il fattore e la sua origine.

## Domande generali {#questions}

Uso in parallelo con Paxon 3
:   I due programmi possono essere installati e funzionare contemporaneamente, ma non usare la stessa porta. Vedi
    [Passaggio da Paxon 3](page:from-paxon3).

Licenza
:   Paxon NT è software libero, il codice sorgente è su [GitHub](https://github.com/udvlp/Paxon-NT).

`paxon-core`
:   Il processo che gestisce dispositivi e connessioni. Si avvia e termina con il programma.

Trasmissione di dati su Internet
:   Solo tramite dispositivi come [AXUDP](page:axudp), nella ricerca di [nuove versioni](page:updates#automatic) e, se configurato, verso un
    [Paxon su un altro computer](page:remote-overview). Il manuale lo apre il tuo browser.

Dispositivi mobili
:   L’app Paxon Remote comanda un Paxon su un altro computer.

Paxon nel browser
:   La finestra funziona anche in un browser desktop e comanda allora un Paxon su un altro computer; vedi
    [La finestra nel browser](page:browser).

## Abbreviazioni {#glossary}

AFSK, FSK
:   (Audio) Frequency Shift Keying. L’AFSK commuta toni audio (300 e 1200 bit/s), l’FSK secondo G3RUH direttamente la portante
    (9600 bit/s).

DAMA
:   Demand Assigned Multiple Access: il digipeater assegna il canale alle stazioni tramite polling.

DCD
:   Data Carrier Detect, il rilevamento di un canale occupato.

FEC
:   Correzione degli errori in avanti, nel packet radio FX.25 e IL2P.

FRACK, T1
:   Tempo di attesa di una conferma prima della ripetizione.

HAMNET
:   Rete IP dei radioamatori su tratte radio proprie.

Maxframe
:   Numero massimo di frame I non confermati.

Persistenza, slottime
:   Accesso al canale con p-persistence: a canale libero si trasmette con la probabilità (persistenza + 1) / 256, altrimenti si decide di
    nuovo dopo uno slottime.

SRTT
:   Smoothed Round Trip Time, tempo di andata e ritorno livellato; Paxon ne ricava T1.

TXDELAY, TXTAIL
:   Ritardo tra il comando del PTT e il primo frame, coda dopo l’ultimo.

## Segnalare errori {#report}

1. Annota la versione in **Info › Informazioni**.
2. Salva in **File › Backup** un [pacchetto di diagnosi](page:backup#diagnosis).
3. Descrivi su [GitHub](https://github.com/udvlp/Paxon-NT/issues) lo svolgimento, il comportamento atteso e quello effettivo e il testo
   esatto del messaggio.

Il pacchetto di diagnosi contiene nominativi e indirizzi e non va inserito in una segnalazione pubblica. Indica soltanto che è disponibile.
