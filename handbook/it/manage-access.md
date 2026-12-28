Il portatile tiene un elenco dei computer con cui lavora; il computer radio un elenco dei computer che autorizza.

## Elenco dei computer {#list}

**Gestisci** alla fine dell’elenco nella barra dei menu apre la finestra di dialogo **Gestisci i computer**.

![La finestra di dialogo «Gestisci i computer»](scene:manage-computers)

- **Nome breve** cambia il nome nella barra dei menu.
- **Sposta su** e **Sposta giù** stabiliscono l’ordine.
- **Rimuovi** elimina la voce e la sua chiave dal portatile. Sul computer radio l’accesso rimane finché non viene bloccato lì.
- **Cambia accesso** sostituisce indirizzo, chiave e relay.

## Cambiare l’accesso {#change}

Necessario dopo una nuova chiave, un nuovo indirizzo o l’attivazione successiva del relay:

1. Scegli il computer e fai clic su **Cambia accesso**.
2. Incolla la nuova riga di accesso o modifica i dati in **A mano**.
3. Fai clic su **OK**. Paxon prova la connessione; se il computer radio non è raggiungibile, **Applica comunque** salva l’accesso senza
   verificarlo.
4. Chiudi **Gestisci i computer** con **OK**.

Se la modifica riguarda il computer attualmente in uso, ha effetto dal prossimo avvio di Paxon.

## Computer autorizzati {#allowed}

Sul computer radio **Raggiungibile da altri computer** mostra in **Computer autorizzati** ogni accesso rilasciato con la data dell’ultima
connessione.

- **Blocca** disconnette subito il computer e rende non valida la sua chiave, anche sul relay.
- **Autorizza un computer** con un nome già esistente genera una nuova chiave; quella vecchia perde la sua validità.

Usa per ogni computer un nome proprio; non si distingue tra maiuscole e minuscole. Così si può bloccare un apparecchio smarrito senza rinnovare
gli altri accessi.

::: since 4.0.4061
**Raggiungibile da altri computer** si apre anche dal portatile mentre lavora con il computer radio, il cui nome compare nel titolo.
Indirizzo di rete, relay, server KISS e AGWPE e computer autorizzati sono allora quelli del computer radio. Ogni computer autorizzato può
autorizzarne altri e bloccarli. Dopo la perdita di un apparecchio controlla quindi che l’elenco non contenga voci sconosciute.

Paxon chiede conferma prima che il portatile si chiuda fuori da solo:

- L’indirizzo di rete o il relay tramite cui è connesso viene modificato o disattivato.
- Paxon sul computer radio deve terminare con l’ultima finestra o subito.
- Il suo stesso accesso viene bloccato o riceve una nuova chiave.

Per autorizzare e bloccare computer dal portatile, il core sul computer radio deve avere almeno la versione 4.0.4061. I servizi si
configurano sul computer radio stesso.
:::

## Versioni {#versions}

Al collegamento finestra e core si scambiano le versioni. Versioni diverse lavorano insieme finché il protocollo corrisponde. Altrimenti Paxon
indica entrambe le versioni e il lato da aggiornare. I dispositivi di un tipo più recente la finestra li offre solo se il core li conosce; una
finestra meno recente non li mostra.

| Core sul computer radio | Procedura |
|---|---|
| meno recente della finestra | Paxon propone di aggiornare l’altro lato |
| più recente della finestra | [aggiornare Paxon sul portatile](page:updates) |

## Aggiornare l’altro lato {#update}

Se il core è meno recente, nella barra dei menu, a sinistra del computer, appare un pulsante evidenziato con «Core» e la versione del
portatile. Un clic su di esso aggiorna l’altro lato. «Aggiorna …» nell’elenco dei computer fa lo stesso.

Il computer radio scarica da GitHub la stessa versione che gira sul portatile, ne verifica il checksum, la installa e si riavvia. Per alcuni
minuti non è raggiungibile; poi riprende le connessioni radio.

::: since 4.0.4066
Mentre l’altro lato installa, il pulsante è grigio.
:::

| Installazione sul computer radio | Aggiornamento dal portatile |
|---|---|
| Pacchetti Linux, core come servizio del computer | sì |
| Pacchetti Linux, altre modalità | no; gestore dei pacchetti del computer radio |
| AppImage, macOS | sì |
| Windows, core come servizio del computer | sì |
| Programma di installazione per Windows, altre modalità | solo con una finestra aperta sul computer radio |
| ZIP, `tar.gz` | no |

## Risoluzione dei problemi {#trouble}

«Paxon su … non può aggiornarsi da solo»
:   Il messaggio indica il motivo, di solito il tipo di installazione secondo la tabella precedente. Aggiorna il computer radio a mano.

«… manca il servizio PaxonCoreUpdate»
:   Il servizio Windows proviene da una versione meno recente. Esegui sul computer radio, come amministratore,
    `paxon-core --install-service --system`.

«… ha già questa versione o una più recente»
:   L’aggiornamento è già avvenuto. Paxon si ricollega dopo il riavvio del core.
