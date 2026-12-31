Dopo l’aggiunta di un computer radio la finestra lavora con il core di quel computer. Uso e finestre di dialogo corrispondono all’uso
locale; ci sono differenze con i file, con più finestre e in caso di connessione interrotta.

## Cambiare computer {#switch}

Il nome a destra nella barra dei menu apre l’elenco dei computer. Dalla tastiera lo apre `Ctrl` con il tasto a sinistra di `1`.

![L’elenco dei computer nella barra dei menu](scene:computers)

- La prima voce è il proprio computer, riconoscibile dall’aggiunta «(locale)».
- Uno schermo accanto al nome indica il proprio computer, un globo un altro.
- Il punto sull’icona è verde quando la connessione c’è, altrimenti rosso.
- Il tooltip indica versione, modalità, tempo di attività, numero delle finestre, indirizzo e collegamento al relay.

Quando cambi computer, le connessioni radio di entrambi restano, se il core lì
[continua senza finestra](page:without-window). Al prossimo avvio Paxon si collega al computer scelto per ultimo.
La finestra tiene gli elenchi della finestra di dialogo **Connetti** separati per ogni computer.

## Inviare file {#send}

[Invio di file](page:send-files) sceglie i file sul portatile. Paxon li carica prima sul computer radio; la barra di stato mostra
l’avanzamento. Poi inizia il trasferimento via radio. Da quel momento un’interruzione della connessione con il portatile non lo influenza
più. Se la stazione remota si disconnette durante il caricamento, Paxon non invia il file e lo segnala.

## Prelevare file {#fetch}

I file ricevuti si trovano sul computer radio. «File su …» nel menu **File** ne mostra le cartelle, a partire dalla cartella di ricezione:

1. Scegli il file; con **Cartella superiore** raggiungi le altre cartelle e unità.
2. Fai clic su **Scarica** e scegli dove salvarlo sul portatile.

![La cartella di ricezione del computer radio](scene:computer-files)

I file delle chiavi non si possono scaricare. La stessa vista compare quando scegli una cartella nelle impostazioni, perché essa si trova
sul computer radio.

## Più finestre {#windows}

Più finestre possono lavorare contemporaneamente con un core, per esempio una sul computer radio e una sul portatile. Tutte mostrano le
stesse connessioni, console e impostazioni; il testo inviato compare ovunque. L’area di input appartiene alla singola finestra.

Se due finestre modificano contemporaneamente le impostazioni, vale la prima modifica. L’altra finestra segnala da quale computer proviene e
adotta il nuovo stato; ripeti allora la tua modifica.

Sullo stesso computer un altro avvio del programma apre una seconda finestra solo se in **Funzionamento senza finestra** è attivata
l’opzione **Un nuovo avvio apre un’altra finestra con le stesse connessioni**.

## Connessione interrotta {#interrupted}

Se la connessione con il computer radio cade, dopo tre secondi compare un avviso sopra le console:

![Avviso di connessione interrotta con il computer radio](scene:link-lost)

- Paxon si ricollega da sé, alla fine ogni dieci secondi. **Riprova ora** avvia subito un tentativo.
- **Lavora su questo computer** passa al core locale.
- Nel frattempo il computer radio prosegue connessioni radio e trasferimenti in corso. Dopo il ricollegamento le console mostrano il testo
  ricevuto nel frattempo.
- Le righe inserite durante l’interruzione non vengono inviate, nemmeno in seguito. L’avviso ne indica il numero.

Se all’avvio del programma il computer radio non è raggiungibile, Paxon ripete il tentativo finché la domanda è aperta.
**Lavora su questo computer** avvia invece il core locale.

## Limitazioni {#limits}

- I servizi si configurano sul computer radio stesso, non dal portatile. Per gli accessi vedi
  [Computer autorizzati](page:manage-access#allowed).
- **File › Backup** comprende solo il proprio computer. Il backup del computer radio si fa lì o con
  [`paxon-core --backup`](page:server#backup).
- Ogni finestra riproduce suoni e mostra notifiche secondo le proprie impostazioni.

## Risoluzione dei problemi {#trouble}

La connessione cade ripetutamente
:   Controlla Wi-Fi e funzioni di risparmio energetico di entrambi i computer. Il computer radio non deve andare in sospensione.

«… non conosce più questo computer»
:   La chiave è stata bloccata o sostituita. Autorizza lì di nuovo il computer e inserisci la nuova riga di accesso con
    **Inserisci un nuovo accesso**.

«Paxon sull’altro computer è troppo vecchio …»
:   La funzione richiede una versione più recente sul computer radio; vedi [Aggiornare l’altro lato](page:manage-access#update).
