Tasti, [cartelle e file](page:reference#files) e [opzioni della riga di comando](page:reference#command-line). Su macOS `Cmd` corrisponde al
tasto `Ctrl`.

## Canali {#channels}

| Tasto | Effetto |
|---|---|
| Da `F1` a `F10` | canali da 1 a 10 |
| `Maiusc` e da `F1` a `F10` | canali da 11 a 20 |
| `Ctrl` e da `F1` a `F10` | canali da 21 a 30 |
| `F12` | monitor e stazioni ascoltate |
| `Esc` | riga di comando: `c DB0XYZ` connette, `d` disconnette |

## Area di input {#input}

| Tasto | Effetto |
|---|---|
| `Invio` | invia la riga in cui si trova il cursore |
| `Ctrl` e `Invio` | nuova riga senza inviare |
| `Ctrl`, `Maiusc` e `Invio` | invia la riga senza il CR finale |
| `Ctrl` e da `1` a `9` | invia la macro di testo da 1 a 9 |
| `Ctrl`, `Maiusc` e da `1` a `0` | inserisce la macro di testo da 1 a 10 nell’area di input |

## Console {#output}

| Tasto | Effetto |
|---|---|
| `Tab` | dalla console all’area di input |
| `Maiusc` e `Tab` | dall’area di input alla console |
| `PagSu`, `PagGiù` | una pagina indietro o avanti |
| `Ctrl` e `PagSu`, `PagGiù` | una riga indietro o avanti |
| `Ctrl` e `Inizio`, `Fine` | all’inizio o alla fine |
| `Ctrl` e `F` | trova |
| `Ctrl` e `G` | trova successivo |
| `Ctrl` e `+`, `-` | font più grande o più piccolo |
| `Ctrl` e `0` | dimensione del font impostata |
| `Ctrl` e `E` | eco locale attivata o disattivata |
| `Ctrl` e `H` | mostra i dati della connessione |

## Elenchi delle BBS {#mailbox}

| Tasto | Effetto |
|---|---|
| `F11` | all’ultimo elenco, di nuovo: alla fine |
| `R` o barra spaziatrice | segna un messaggio da leggere |
| `E` | segna un messaggio da eliminare |
| `Invio` | invia i comandi per i messaggi segnati |
| `Ctrl` e `Freccia su`, `Freccia giù` | elenco precedente o successivo |

## Modificare il testo {#edit}

| Tasto | Effetto |
|---|---|
| `Ctrl` e `C` | copia |
| `Ctrl` e `X` | taglia |
| `Ctrl` e `V` | incolla |
| `Ctrl` e `A` | seleziona tutto |

## Nelle finestre di dialogo {#dialogs}

| Tasto | Dove | Effetto |
|---|---|---|
| Da `F1` a `F12` | **Connetti** | sceglie il canale radio |
| `Ctrl` e `Freccia su`, `Freccia giù` | elenco dei dispositivi | sposta il dispositivo |
| `Ins`, `Canc` | elenco delle stazioni | aggiunge o rimuove una stazione |
| `Invio` | stazioni ascoltate | apre **Connetti** con la stazione |

::: since 4.0.4058
`F1` apre nel browser la pagina del manuale sulla finestra di dialogo o sulla pagina che essa mostra al momento, **Info › Manuale** l’indice.
In **Connetti** e **Invia**, `F1` sceglie un canale come nella finestra principale.
:::

Le lettere sottolineate sono tasti di scelta: `Alt` e `F` apre il menu **File**. Su macOS non esistono.

::: since 4.0.4064
Le colonne di un elenco si spostano trascinandone l’intestazione con il mouse; la linea tra due intestazioni ne cambia la larghezza.
Paxon ricorda l’ordine.
:::

## Esperimenti {#experiments}

**Strumenti › Impostazioni › Avanzate › Esperimenti** attiva funzioni ancora in prova. Possono cambiare o essere rimosse. Un esperimento vale
per il core e quindi per tutte le sue finestre.

La finestra di dialogo indica che cosa fa ogni esperimento. Una casella grigia significa che il core connesso non contiene l’esperimento; il
testo sottostante indica su quale computer è in funzione. Quando un esperimento viene disattivato, **Applica** rimuove anche ciò che è stato
configurato con esso.

## Cartelle e file {#files}

Impostazioni e dati si trovano in una cartella:

| Sistema | Cartella |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

| File o cartella | Contenuto |
|---|---|
| `paxon.toml` | nominativi, dispositivi, canali, testi, cartelle, esperimenti |
| `client.toml` | aspetto, suoni, notifiche, schermata iniziale, ricerca di nuove versioni |
| `state.toml`, `client.state.toml` | connessioni salvate, posizioni delle finestre, ultime voci usate |
| `paxon.toml.bak` | impostazioni prima di una conversione o di un’importazione |
| `paxon.toml.broken` | impostazioni non leggibili; Paxon parte allora dai valori predefiniti |
| `paxon-cores.toml` | altri computer su cui lavora questo Paxon, con le loro chiavi |
| `paxon-clients.toml`, `paxon-relay.key` | chiavi dei computer autorizzati, chiave per il relay |
| `paxon-mailbox` | messaggi e utenti della [BBS di PaxNet](page:paxnet-mailbox) |
| `paxon-paxnet.state` | connessioni di PaxNet tra la chiusura e l’avvio successivo |
| `paxon-convers.toml` | impostazioni dei visitatori nel [convers](page:convers): `/personal`, larghezza, set di caratteri |
| `paxon-axudp-10093.state` | stazioni dell’[accesso utenti AXUDP](page:axudp-users) con i loro indirizzi; al posto di 10093 la sua porta UDP |
| `Database` | database delle stazioni |
| `Station Keys` | chiavi PGP pubbliche delle stazioni |
| `Sound` | suoni |
| `Text Buffers` | testo delle console e contenuto delle aree di input |
| `Incomplete Files` | file incompleti per la ripresa |
| `Backups` | stato prima del ripristino di un [backup](page:backup) |
| `paxon.log`, `paxon-core.log` | registri, con l’estensione `.old` quello precedente |

I file ricevuti si trovano nella [cartella di ricezione](page:receive-files#folder). Esci da Paxon prima di modificare i file a mano.

::: warning
La cartella contiene password e chiavi in chiaro. Per le segnalazioni di errori fornisci solo il
[pacchetto di diagnosi](page:backup#diagnosis).
:::

## Riga di comando {#command-line}

Opzioni di `paxon`:

| Opzione | Effetto |
|---|---|
| `--config test.toml` | usa questo file delle impostazioni, per esempio per un secondo nominativo |
| `--lang EN` | si avvia in questa lingua: `DE`, `EN`, `FR`, `ES`, `IT`, `PT` o `NL` |
| `--import-registry` | importa di nuovo le impostazioni di [Paxon 3](page:from-paxon3) |
| `--import-reg old.reg` | le importa da un’esportazione dell’Editor del Registro di sistema |
| `--version` | stampa la versione |

A ogni file delle impostazioni appartengono propri file associati, a `test.toml` quindi `test.client.toml`, `test.state.toml` e
`test.client.state.toml`. Con file delle impostazioni diversi in cartelle separate Paxon può essere in funzione più volte. Su macOS il
programma si trova in `Paxon.app/Contents/MacOS`.

## Paxon senza finestra {#core}

`paxon-core` gestisce dispositivi e connessioni e normalmente viene avviato dalla finestra. L’avvio diretto è pensato per computer senza
interfaccia grafica:

| Opzione | Effetto |
|---|---|
| `--config FILE` | usa questo file delle impostazioni |
| `--listen INDIRIZZO` | accetta a questo indirizzo connessioni di finestre su altri computer, porta predefinita 7040 |
| `--foreground` | mostra il registro anche nel terminale |
| `--install-service`, `--uninstall-service` | installa o rimuove il core come servizio |
| `--service-status` | mostra lo stato del servizio |
| `--system`, `--user` | sceglie il servizio di sistema o quello dell’utente |
| `--take-data FILE` | trasferisce al servizio di sistema i dati di queste impostazioni |
| `--replace-data` | sostituisce i dati che il servizio ha già; restano nella sottocartella `before <data>` |
| `--setup-paxnet` | configura PaxNet con una serie di domande |
| `--edit` | apre le impostazioni in un editor e le controlla prima di applicarle |
| `--check` | controlla le impostazioni senza modificarle |
| `--list-devices` | elenca porte seriali, modem e schede audio |
| `--status` | mostra lo stato del core in funzione; con `--json` leggibile da programmi |
| `--node NOMINATIVO` | apre il prompt di PaxNet come sysop |
| `--add-client NOME` | genera una chiave per un altro computer; con `--qr` anche come codice QR |
| `--remove-client NOME`, `--clients` | revoca una chiave, le elenca tutte |
| `--relay URL` | imposta il relay tramite il quale il core è raggiungibile; `off` lo disattiva |
| `--backup FILE` | crea un backup; con `--with-texts` compresi i testi, con `--with-keys` le password e le chiavi |
| `--restore FILE` | ripristina un backup; con `--with-keys` anche le chiavi per altri computer e per il relay, solo se questo computer sostituisce quello del backup |
| `--diagnosis FILE` | scrive un pacchetto di diagnosi |
| `--install-update VERSIONE` | installa su Linux questa versione o con `latest` la più recente |
| `--version`, `--help` | stampa la versione o la guida |

::: since 4.0.4069
`--without-mail` tralascia i messaggi della BBS di PaxNet con `--backup` e lascia invariati quelli presenti con `--restore`.
:::

::: since 4.0.4060
`--setup-core` chiede l’accesso per altri computer, nella rete locale o tramite un relay, e configura il servizio, vedi
[Server e Raspberry Pi](page:server#service). Modifica le stesse impostazioni di `--setup-paxnet`.
:::

::: since 4.0.4061
`--self-update` installa la versione più recente tramite il core in esecuzione, senza diritti di amministratore se è il servizio di sistema,
vedi [Aggiornamento](page:server#update). Se nessun core è in esecuzione, sostituisce da sé un’AppImage o l’app macOS, avvia il programma di
installazione su Windows e richiede `sudo` con i pacchetti Linux. Non aggiorna uno ZIP o un `tar.gz`.
:::

::: since 4.0.4066
`--check --ports` verifica i dispositivi del core in funzione senza trasmettere e indica il rimedio per ogni punto, vedi
[Verifica](page:devices#check). L’output è in inglese; i codici di uscita sono quelli di `--status`: 0 senza errori, 1 con errori, 2 senza
core in funzione.
:::

::: since 4.0.4071
`paxon-core --api` e `--mcp` collegano script e agenti IA al core in funzione, `--files CARTELLA` apre loro una cartella per i file,
`--access FILE` porta al core di un altro computer con la riga di accesso contenuta in questo file, vedi
[Script e agenti IA](page:scripts).
:::

`--status` e `--node` usano il core in funzione dell’utente, altrimenti quello del servizio di sistema, e non ne avviano nessuno.
`--setup-paxnet` e `--edit` modificano le impostazioni del servizio di sistema (macOS: dell’utente), tutte le altre opzioni senza `--system`
quelle dell’utente. `--listen` vale per questa esecuzione al posto di `listen` nel file delle impostazioni, insieme a `--install-service` in
modo permanente. `--install-service --system` riavvia un servizio già in funzione.

I pacchetti Linux contengono una pagina di manuale: `man paxon-core`.

La configurazione di un computer senza interfaccia grafica è descritta in [Server e Raspberry Pi](page:server) e
[PaxNet senza desktop](page:paxnet-headless).
