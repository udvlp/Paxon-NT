La finestra di Paxon funziona anche come pagina web nel browser di un computer: [desktop.paxon.app](https://desktop.paxon.app/). Non si installa
nulla. Uso e finestre di dialogo sono quelli della finestra installata; dispositivi e connessioni li gestisce il core sul *computer radio*. Per
telefoni e tablet c’è invece l’app [Paxon Remote](https://remote.paxon.app/).

## Requisiti {#needs}

- Un browser desktop aggiornato con JavaScript e WebAssembly.
- Sul computer radio Paxon NT dalla versione 4.0.4037. Il core lì continua anche [senza finestra](page:without-window).
- Una via tramite `wss://`, di norma il [relay](page:relay). Una pagina caricata via HTTPS non può aprire WebSocket non cifrati (`ws://`) verso
  altri computer; con un indirizzo della [rete locale](page:lan) la connessione quindi non riesce.

## Configurare l’accesso {#setup}

Sul computer radio:

1. [Attiva il relay](page:relay#radio-computer).
2. In **Raggiungibile da altri computer** fai clic su **Autorizza un computer**, assegna un nome, per esempio `browser-laptop`, e fai clic su
   **Autorizza**.
3. Trasferisci la riga di accesso `paxon://connect?…` sul computer con il browser.

Nel browser:

4. Apri [desktop.paxon.app](https://desktop.paxon.app/). Compare la finestra di dialogo **Aggiungi un altro computer**.
5. Incolla la riga in **Riga di accesso** con `Ctrl+V`. La pagina non la prende da sé dagli appunti.
6. Fai clic su **OK**. Paxon prova la connessione e passa al computer radio.

In seguito la pagina si collega da sé al computer scelto per ultimo. Altri computer si aggiungono [a destra nella barra dei
menu](page:working-remotely#switch), come nella finestra installata.

La riga di accesso si può anche aggiungere all’indirizzo dopo un `#`: `https://desktop.paxon.app/#paxon://connect?…`. Il browser non trasmette
questa parte al server web, e la pagina la toglie subito dalla barra degli indirizzi.

::: warning
La riga di accesso contiene la chiave e dà [accesso completo](page:remote-overview#security). Non passare mai ad altri l’indirizzo con la riga
aggiunta e non salvarlo tra i segnalibri. Ogni browser riceve un accesso proprio, così lo si può bloccare singolarmente.
:::

## Dati salvati {#storage}

Le impostazioni della finestra, le aree di input, l’elenco dei computer e le loro chiavi si trovano nella memoria locale del browser. Se i dati
del sito vengono cancellati, vanno persi; i dati del computer radio non ne sono toccati.

Su un computer altrui:

1. Apri la pagina in una finestra privata e chiudila dopo l’uso.
2. Blocca poi l’accesso sul computer radio in **Computer autorizzati**; vedi [Accessi](page:manage-access#allowed).

## Chiusura e interruzione {#interrupted}

Le connessioni radio le mantiene il core. Restano attive se chiudi o ricarichi la pagina o se cade la rete, purché il core
[continui senza finestra](page:without-window). Dopo un’interruzione la pagina si ricollega da sé; le console mostrano allora il testo ricevuto
nel frattempo. Le righe inserite durante l’interruzione [non vengono inviate](page:working-remotely#interrupted).

In ogni browser Paxon è attivo in una sola scheda. Una seconda scheda propone con «Usalo qui» di prendere la finestra; la prima allora la cede.

## Differenze rispetto alla finestra installata {#differences}

| Funzione | Nel browser |
|---|---|
| Finestre di dialogo | riquadri all’interno della pagina |
| [Invio di file](page:send-files) | scelta dei file del browser, oppure trascinamento sulla finestra |
| File ricevuti | restano nella cartella di ricezione del computer radio; si prelevano con [«File su …»](page:working-remotely#fetch) |
| File che la finestra salva (testo di una console, [registrazione](page:monitor#record), file prelevati) | download del browser |
| **Incolla** nel menu contestuale | il browser chiede il permesso; `Ctrl+V` non ne ha bisogno |
| Suoni | solo dopo il primo clic nella pagina; un tuo file audio oltre 1 MB resta solo finché non chiudi la pagina |
| Notifiche | dopo il permesso; il browser lo chiede quando le attivi o alla prima notifica |
| Tasti del browser | `Ctrl+W`, `Ctrl+N` e `Ctrl+T` non arrivano a Paxon |
| Aggiornamento | non occorre; la pagina è sempre la versione più recente e per un core con un protocollo più vecchio carica quella adatta |

Non sono compresi:

- un core proprio con dispositivi e la configurazione di servizi,
- il [backup](page:backup) e la ricerca di nuove versioni,
- la firma con [PGP](page:pgp); le firme ricevute le verifica sempre il computer radio,
- l’[aggiornamento dell’altro lato](page:manage-access#update).

## Risoluzione dei problemi {#trouble}

«L’altro computer non è raggiungibile»
:   Il computer radio è spento o non è connesso al relay, oppure l’accesso contiene solo un indirizzo. Attiva il relay, poi autorizza di nuovo
    il browser con lo stesso nome e usa la nuova riga di accesso.

«La riga di accesso non contiene un relay…»; **OK** resta grigio
:   Quando il browser è stato autorizzato, il relay non era attivo sul computer radio. Attivalo, poi autorizza di nuovo il browser con lo stesso
    nome e usa la nuova riga di accesso.

«L’altro computer non conosce questa chiave»
:   L’accesso è stato bloccato o rilasciato di nuovo con lo stesso nome. Autorizza di nuovo il browser.

«Paxon sull’altro computer è troppo vecchio …»
:   Sul computer radio è in uso una versione precedente alla 4.0.4037. Aggiornala lì.

«Paxon è già aperto in un’altra scheda.»
:   «Usalo qui» porta la finestra in questa scheda.

«Paxon si è fermato per un errore.»
:   «Ricarica» riavvia la finestra. Le connessioni radio restano attive.

La pagina chiede un accesso a ogni apertura
:   Il browser cancella i dati del sito alla chiusura, oppure la finestra è privata.

Nessun suono o nessuna notifica
:   Fai clic una volta nella pagina. Controlla nelle impostazioni del browser se la pagina può mostrare notifiche e riprodurre suoni.
