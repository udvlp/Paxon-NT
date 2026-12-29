Per impostazione predefinita Paxon termina con l’ultima finestra. Per l’uso a distanza o senza sorveglianza il core può funzionare
indipendentemente da essa.

## Stabilire la modalità {#modes}

1. Fai clic sul nome del computer a destra nella barra dei menu e scegli **Raggiungibile da altri computer**.
2. Scegli nella pagina **Funzionamento senza finestra** una delle quattro modalità.
3. Fai clic su **OK** o **Applica**.

![La pagina «Funzionamento senza finestra» con le quattro modalità](scene:without-window)

**solo finché una finestra è aperta**
:   Predefinita. All’uscita Paxon salva le connessioni aperte e le riprende al prossimo avvio, se la stazione remota mantiene ancora il
    link. Se [PaxNet](page:paxnet-overview) è attivato, il core continua fino all’uscita dalla sessione.

**dopo la chiusura, fino alla tua uscita dalla sessione**
:   Il core resta attivo in background dopo l’ultima finestra. Una nuova finestra riprende le connessioni esistenti.

**dal tuo accesso, anche senza finestra (servizio per te)**
:   Il core si avvia con il tuo accesso e usa impostazioni, diritti e scheda audio del tuo account utente.

**dall’avvio del computer, anche senza accesso (servizio del computer)**
:   Il core si avvia con il sistema. Questa modalità è adatta a un computer radio su cui nessuno effettua l’accesso.

Sotto, «Ora» mostra la modalità attuale, il tempo di attività e il numero delle finestre. Al cambio di modalità Paxon rimuove il servizio
precedente; i suoi dati rimangono.

## Servizio per te {#user-service}

| Sistema | Realizzazione |
|---|---|
| Linux | unità systemd `paxon-core.service` dell’utente |
| macOS | LaunchAgent `app.paxon.core`, nelle impostazioni di sistema tra gli elementi login |
| Windows | attività all’accesso |

systemd termina i servizi di un utente con la sua ultima sessione. Se il core deve continuare oltre, esegui `loginctl enable-linger`.

## Servizio del computer {#system-service}

La configurazione richiede diritti di amministratore. Il servizio lavora con un account proprio e riprende impostazioni, stazioni e testi
nella sua cartella dei dati:

| Sistema | Cartella dei dati | Accesso per le finestre di questo computer |
|---|---|---|
| Linux | `/var/lib/paxon` | membri del gruppo `paxon` |
| macOS | `/Library/Application Support/Paxon NT` | membri del gruppo `_paxon` |
| Windows | `%ProgramData%\Paxon NT` | l’utente che ha configurato il servizio |

Su Linux e macOS Paxon aggiunge il tuo account al gruppo; ha effetto dopo un nuovo accesso. Con il servizio anche la cartella di ricezione
(`received`) e la cartella dei comandi remoti si trovano nella cartella dei dati.

Se il servizio ha ancora dati di un’installazione precedente, Paxon chiede se quelli attuali devono sostituirli. I dati sostituiti restano
nella sottocartella `before <data>` della cartella dei dati, anche le chiavi di altri computer; il servizio allora non le conosce più.

Una finestra con il file delle impostazioni standard lavora poi con il servizio in funzione, invece di avviare un proprio core. Su Windows il
servizio si chiama `PaxonCore`, gira come `LocalService` e riceve la regola del firewall «Paxon NT Core» per reti private e di dominio.

::: warning
Su macOS un servizio del computer non ha accesso al microfono. Con il [soundmodem](page:soundmodem) lì è necessario
**dal tuo accesso, anche senza finestra**. Su Linux il servizio accede alla scheda audio direttamente tramite ALSA; se la occupa una sessione
desktop, scegli anche in questo caso il servizio per il tuo account.
:::

La configurazione è possibile solo con il file delle impostazioni standard, non in una finestra avviata con `--config` né da un’AppImage.

## Domanda all’uscita {#exit}

Se il core termina con la finestra e c’è ancora una connessione, alla chiusura Paxon chiede:

- **Continua in background** mantiene le connessioni senza finestra.
- **Esci** le salva per il prossimo avvio.

**Non chiedere più** rende permanente la risposta. Per il funzionamento in background corrisponde alla seconda modalità.

## Terminare il core {#stop}

**Termina Paxon del tutto** nella stessa pagina termina il core e tutte le finestre; anche quelle su altri computer perdono la connessione. Un
servizio configurato si riavvia al prossimo accesso o al prossimo avvio del computer.

## Risoluzione dei problemi {#trouble}

«il tuo account utente non può lavorare con esso»
:   L’account non appartiene al gruppo del servizio, oppure dopo l’inserimento non hai ancora effettuato un nuovo accesso.

Il servizio non si avvia
:   La causa è in `paxon-core.log` nella cartella dei dati, su Linux anche in `journalctl -u paxon-core`, su macOS nel registro di sistema, su
    Windows nel Visualizzatore eventi con origine `PaxonCore`. Lì sono anche le connessioni respinte.

La porta seriale non è accessibile dal servizio
:   Su Linux l’account `paxon` deve appartenere al gruppo del dispositivo, di solito `dialout`: `sudo usermod -aG dialout paxon`, poi
    `sudo systemctl restart paxon-core`.
