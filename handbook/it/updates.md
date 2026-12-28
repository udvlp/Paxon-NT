Paxon può cercare nuove versioni su GitHub e installarle. Impostazioni e dati rimangono.

## Ricerca automatica {#automatic}

Se hai dato il consenso al primo avvio, Paxon chiede a ogni avvio e poi ogni ora. L’impostazione si chiama
**Cerca regolarmente nuove versioni di Paxon** e si trova in **Strumenti › Impostazioni › Avanzate**.

La richiesta va a `api.github.com`. GitHub viene a conoscenza di indirizzo IP, ora e versione del programma (`User-Agent: Paxon-NT/…`),
nient’altro.

Una nuova versione appare come pulsante evidenziato con il suo numero nella barra dei menu, a sinistra del computer. Un clic su di esso la
scarica, la installa e riavvia Paxon. Poi riprende le connessioni esistenti. Con ZIP e `tar.gz` il clic apre la pagina di download.

## Ricerca manuale {#now}

La ricerca manuale interroga GitHub anche se quella automatica è disattivata.

1. Scegli **Info › Cerca aggiornamenti**.
2. Conferma l’installazione della versione trovata con **Sì**.
3. Paxon la scarica, la installa e si riavvia. Poi riprende le connessioni esistenti come dopo
   l’[uscita](page:connecting#quit).

| Pacchetto | Installazione |
|---|---|
| Programma di installazione per Windows | da parte di Paxon; Windows chiede i diritti di amministratore |
| macOS, AppImage | da parte di Paxon |
| Pacchetti Linux | da parte di Paxon, dopo l’inserimento della password di amministratore |
| ZIP, `tar.gz` | a mano; Paxon apre la pagina di download |

## Verifica del download {#check}

Il pacchetto e `SHA256SUMS.txt` provengono dalla stessa release su GitHub. L’installazione avviene solo se il checksum corrisponde, su Windows
inoltre solo con una firma valida dello stesso autore del programma installato.

*Pacchetti Linux*
:   Il sistema chiede la password tramite `pkexec`. Poi `paxon-core` scarica con diritti di root i pacchetti `paxon-core` e `paxon`, li
    verifica e li installa con il gestore dei pacchetti. Prima del riavvio Paxon chiede conferma.

*AppImage*
:   Se il file si chiama come nella release (`Paxon-<version>-x86_64.AppImage`), anche quello nuovo porta il nome della release. Un file
    rinominato mantiene il suo nome.

Se Paxon lavora in background o senza finestra, anche questa parte viene sostituita e riavviata.

## Modifiche {#whats-new}

Tutte le modifiche sono nel [registro delle modifiche](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.md). La versione installata è
indicata in **Info › Informazioni**.

## Risoluzione dei problemi {#trouble}

«La ricerca di una nuova versione non è riuscita»
:   Nessuna connessione a GitHub, per esempio per mancanza di accesso a Internet o per un firewall. Paxon ripete la ricerca.

«Impossibile installare Paxon NT … da qui, perché …»
:   Su Linux manca `pkexec` oppure, nella sessione, un agente polkit che chieda la password. Installa i pacchetti a mano.

«Impossibile scaricare Paxon NT …»
:   Scarica il pacchetto a mano e [installalo](page:install) sopra la versione esistente.
