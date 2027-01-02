L’accesso utenti AXUDP accetta stazioni da qualsiasi indirizzo senza che siano inserite: per un digipeater che gli utenti raggiungono via
Internet o HAMNET. Una tratta verso una stazione remota fissa è invece un dispositivo [AXUDP](page:axudp).

## Stazioni remote adatte {#hardware}

Qualsiasi programma che trasmetta AXUDP con checksum (FCS) e riceva le risposte sulla stessa porta UDP, per esempio:

| Software della stazione remota | Da inserire lì |
|---|---|
| Paxon NT | un dispositivo [AXUDP](page:axudp) con indirizzo e porta UDP dell’accesso, keepalive attivo |

Finora l’accesso è stato provato solo con Paxon NT.

## Requisiti {#needs}

- un indirizzo fisso o un nome DNS dinamico,
- nel router un inoltro della porta UDP locale al computer, oltre a una regola che la ammetta nel firewall di quest’ultimo.

Agli utenti non serve nessuna delle due cose: le risposte vanno all’indirizzo e alla porta da cui è arrivato il loro ultimo frame, e così
passano il loro router.

## Configurazione {#setup}

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `AXUDP accesso utenti`.
2. La porta locale resta 10093, se non è stato concordato altro.
3. Fai clic su **OK** e poi su **Applica**.
4. Comunica agli utenti l’indirizzo, la porta UDP e il nominativo del digipeater.

È possibile un solo accesso utenti per porta UDP locale. I dispositivi AXUDP con stazione remota fissa possono usare la stessa porta: ciò
che arriva da uno dei loro indirizzi va al loro dispositivo, tutto il resto all’accesso utenti.

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Porta UDP locale** | porta di ricezione, che gli utenti inseriscono come porta di destinazione |
| **Inoltra i frame tra queste stazioni anche direttamente** | i frame per un nominativo noto vanno in più direttamente alla sua stazione; senza questa impostazione gli utenti sentono solo il digipeater |

::: since 4.0.4074
Le stazioni possono anche accedervi con nominativo e password: [Accesso con password all’accesso utenti AXUDP](page:paxnet-ports#login).
:::

## Assegnazione dei nominativi {#calls}

Per ogni nominativo con il suo SSID, Paxon ricorda indirizzo e porta dell’ultimo frame. Conta la stazione che lo ha trasmesso: l’ultimo
digipeater con il bit H impostato, altrimenti il mittente.

| Frame | Va a |
|---|---|
| per un nominativo noto | il suo ultimo indirizzo |
| SSID sconosciuto | tutte le stazioni dello stesso nominativo con un altro SSID |
| frame UI per un nominativo sconosciuto, per esempio un beacon | tutte le stazioni con un segno di vita negli ultimi 15 minuti |
| altro frame per un nominativo sconosciuto | nessuno |

- Ogni datagramma è un segno di vita, anche un keepalive vuoto.
- Dopo 24 ore senza segni di vita una stazione viene dimenticata. L’assegnazione resta dopo un riavvio.
- Si conservano al massimo 1000 stazioni, 32 per indirizzo IP; oltre, spariscono quelle silenziose da più tempo.
- Durante una connessione un nominativo cambia indirizzo solo quando il vecchio tace da 60 secondi.

## Risoluzione dei problemi {#trouble}

**Pronto**, ma nessuna stazione nota
:   Non arriva nulla: controlla l’inoltro della porta, il firewall e i dati inseriti dagli utenti.

Una connessione a un utente resta senza risposta
:   Un utente diventa noto solo con un proprio frame, per esempio una connessione o un beacon. Senza keepalive il suo router richiude
    presto il passaggio.

«un altro dispositivo vi è già l’accesso utenti»
:   Due accessi utenti hanno la stessa porta UDP locale.

::: warning
AXUDP non prevede autenticazione. Senza password, all’accesso utenti chiunque può trasmettere con qualsiasi nominativo e riceverne i frame. Non concedere
lì diritti in base al solo nominativo.
:::
