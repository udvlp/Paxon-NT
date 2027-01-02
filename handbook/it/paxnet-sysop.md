Il sysop modifica le impostazioni del nodo al prompt, anche via radio. I comandi corrispondono in gran parte a quelli di FlexNet.

## Password {#password}

Inserisci in **Strumenti › PaxNet** una **Password sysop** di almeno 20 caratteri, meglio se più di 40 caratteri casuali. Una più corta
disattiva l’accesso dall’esterno. Via radio non si può modificare.

## Accesso {#login}

```
=>sysop
DB0XYZ> 6 9 7 23 16
```

I numeri sono posizioni nella password, contate da 1. La risposta contiene i caratteri in queste posizioni, in quest’ordine e senza spazi;
prima e dopo può esserci testo qualsiasi, la riga può avere al massimo 80 caratteri. In caso di successo il nodo risponde `*** ok`, in
caso di insuccesso compare solo il prompt. Se l’accesso è ancora valido lo mostra `MODE`.

Paxon risponde da sé alla richiesta se per la stazione è inserita una password del tipo **Sysop** con il metodo `BayCom`, vedi
[Password](page:passwords).

Dopo tre risposte sbagliate la stazione è bloccata su questa porta per 60 minuti. `*** not possible` significa blocco o password mancante.
L’accesso vale fino alla fine della connessione.

::: warning
Tutto ciò che viene trasmesso può essere letto da altri. Ogni accesso rivela cinque caratteri della password, e i nominativi dei mittenti si
possono falsificare. Dopo l’accesso tutto su questa connessione è considerato inviato dal sysop: chi trasmette con lo stesso nominativo può
inserirvi comandi. Usa una password lunga e casuale solo per questo nodo e cambiala dopo molti accessi.
:::

## Gestore al computer {#local}

Tramite il canale «PaxNet» nella finestra di dialogo **Connetti** e con `paxon-core --node` sei sysop senza password. Qui le modifiche hanno
effetto subito e senza conferma.

## Comandi {#commands}

| Comando | Effetto |
|---|---|
| `MY DB0XYZ 0 9` | nominativo e intervallo di SSID |
| `L 2 DB0ABC` | inserisce un vicino, riga come nella pagina [Vicini](page:paxnet-neighbours#add) |
| `L - 2 DB0ABC` | rimuove un vicino |
| `MODE` | porte con proprietà e TX delay |
| `MODE 1 +mk` | stabilisce da capo le proprietà della porta 1; ciò che non è indicato è disattivato |
| `P N 2 5` | la porta 5 riceve il numero 2 |
| `P I 30` | minuti fino alla disconnessione degli utenti inattivi, come `SET TIMEOUT` |
| `P T 25 1` | TX delay della porta 1, in 10 ms |
| `SET ALIAS GIESS` | alias in NET/ROM |
| `SET HORIZON 3000` | orizzonte, allo stesso modo `NODES`, `CONNECTS`, `TIMEOUT` |
| `READ I` | mostra un testo o un elenco |
| `WRITE I` | sostituisce un testo o un elenco |
| `KILL 12` | chiude una connessione, numero da `USERS` |
| `RESET 2 DB0ABC` | ristabilisce il link con il vicino |
| `COMMIT` | conferma le modifiche in prova (fino a 4.0.4073 `OK`) |

Dopo l’accesso `H` elenca anche questi comandi.

Caratteri per `MODE`: `+` PaxNet attivo sulla porta, `-` disattivato, `a` trova da sé i vicini FlexNet, `m` master DAMA, `n` `NODES`, `k` solo
nodi, `p` riservato a PaxNet.

::: since 4.0.4066
Sui canali con la proprietà [solo accesso](page:paxnet-ports#access) valgono solo `+` e `-`.
:::

Dopo `P T` la porta si riavvia; le sue connessioni terminano.

Una porta attraverso cui sei connesso si riavvia o sparisce solo 10 secondi dopo la risposta, perché ti arrivi ancora; ogni altra subito
(fino alla 4.0.4074 ogni porta in funzione dopo 20 secondi). Se arrivi via NET/ROM, ogni porta in funzione attende.

::: since 4.0.4060
| Comando | Effetto |
|---|---|
| `MONITOR` | mostra i frame di tutte le porte fino a una riga vuota |
| `MONITOR 1 DL*` | solo la porta 1 e i nominativi che corrispondono al modello; sono possibili anche più porte |

`TRACE` fa lo stesso. Il nodo non mostra i frame della tua connessione né quelli delle connessioni di altri sysop che usano anch’essi
`MONITOR`, anche su un altro nodo della frequenza, perché ogni riga ne provocherebbe di nuovi. Via NET/ROM non vedi i link tra nodi NET/ROM.
Se il link non tiene il passo, alcune righe vengono omesse: `*** 12 frames lost`.
:::

::: since 4.0.4065
| Comando | Effetto |
|---|---|
| `PING 1:DB0ABC` | cinque frame TEST a una stazione e il tempo delle risposte in ms, fino all’immissione di una riga; senza porta il nodo sceglie il percorso come con `CONNECT` |
| `CAL 2 5` | la porta 2 trasmette per 5 minuti un segnale di prova per regolare la deviazione; senza numero per un minuto, al massimo 60; `CAL 2 0` lo termina |
| `TALK * Riavvio alle 20` | invia una riga a tutti quelli al prompt e nel convers |
| `STAT R` | azzera i contatori di `STAT` e `PARMS`; `STAT` mostra poi da quando contano |
| `P P 63 1` | persistenza della porta 1, da 0 a 255 |
| `P W 10 1` | slottime della porta 1, in 10 ms |
| `RESET 2` | chiude la porta 2 e la riapre, per esempio se il TNC è bloccato |
| `MODE` | mostra anche persistenza, slottime e stato: `ok`, `starting`, `down` con la durata del guasto oppure il tempo fino al riavvio |

`CAL` è disponibile con 6PACK, SRP, PR430 e il soundmodem, che trasmette `Mark` e `Space` alternati, vedi
[Calibrazione](page:devices#calibrate). Nel frattempo le connessioni sulla porta restano in attesa, anche la tua.

Quanto detto per `P T` vale anche per `P P` e `P W`. Anche `RESET 2` termina le connessioni della porta. Se quella porta è la tua unica via
al nodo, un riavvio non riuscito ti chiude fuori.
:::

::: since 4.0.4074
`P T`, `P P` e `P W` hanno effetto subito e senza riavvio; le connessioni restano attive. Solo un modem AATiS e un TNC con IPKISS si
riavviano.

| Comando | Effetto |
|---|---|
| `ATTACH 16 AXUDP 192.0.2.1 L1234 D2345 DB0ABC` | porta 16 via AXUDP verso questo indirizzo: porta UDP propria 1234, là 2345, nome DB0ABC |
| `ATTACH 17 AXIP node.example.org` | porta 17 via AXIP |
| `ATTACH 18 IPKISS 192.0.2.9` | porta 18 via IPKISS verso un TNC; seguito da `AXIP`: direttamente su IP, da `NOCRC`: il TNC non invia il checksum |
| `ATTACH 3 6PACK /dev/ttyUSB0 38400 K1 2m` | porta 3 con un TNC 6PACK su questa porta seriale: 38400 baud, TNC 1 nell’anello, nome 2m |
| `ATTACH 4 KISS COM3 9600` | porta 4 con un TNC KISS |
| `ATTACH 5 DIREWOLF localhost` | porta 5 via Direwolf sullo stesso computer |
| `ATTACH` | le porte che `ATTACH` può creare, ciascuna come riga da digitare |
| `ATTACH ?` | porte seriali del computer e le porte che le usano |
| `DETACH 16` | rimuove la porta 16 |

| Dispositivo | Opzioni dopo la porta seriale o l’indirizzo |
|---|---|
| `6PACK`, `SRP` | velocità, `K`: numero del TNC nell’anello |
| `KISS` | velocità, `K`: porta KISS, `SMACK`, `RMNC` o `NOCRC`: checksum |
| `TNC7MULTI` | velocità, `R`: velocità sul canale |
| `PR430` | nessuna |
| `AATIS` | al posto della porta seriale `AS296` o `AS607`, si può omettere; velocità sul canale |
| `DIREWOLF`, `AGWPE` | `D`: porta TCP, `K`: canale radio |

Le opzioni e il nome si possono omettere; le porte UDP sono allora 10093 con AXUDP e 93 con IPKISS. Se il numero è già occupato, la porta
riceve i nuovi valori e mantiene quelli non indicati, il suo numero e i suoi vicini. Una porta nuova funziona subito. Una in funzione si
riavvia o sparisce; le sue connessioni cadono. Via radio entrambi i comandi sono prima [in prova](page:paxnet-sysop#trial). Dopo `DETACH` i
vicini restano registrati per il numero; `L -` li rimuove.

Sotto Linux il servizio ha bisogno di [permessi](page:paxnet-headless#rights) per AXIP e IPKISS, che si concedono solo al computer.
Impostali prima del primo `ATTACH`: senza di essi la porta è registrata ma non funziona, e `MODE` mostra `down`.

Un altro TNC nello stesso anello, o un’altra porta KISS dello stesso TNC, riprende la velocità e gli altri valori dal primo. TXDELAY,
persistenza e slottime si impostano con `P T`, `P P` e `P W`. Il soundmodem, i TNC in hostmode, i modem PACTOR, FlexNet e AXUDP per utenti si
configurano al computer.
:::

## Testi ed elenchi {#texts}

| Sigla | Contenuto |
|---|---|
| `C` | saluto |
| `I`, `A`, `H` | risposte a `INFO`, `AKTUELL`, `HELP` |
| `B` | beacon |
| `S` | vie di ricerca per `FIND` |
| `T` | canali su un solo trasmettitore |
| `V` | partner del convers |
| `X` | lista di blocco |

::: since 4.0.4060
`M` indica i [comandi propri](page:paxnet-setup#commands) del nodo. Le modifiche hanno effetto immediato.
:::

::: since 4.0.4069
`R` contiene le rubriche della [BBS](page:paxnet-mailbox#setup), una per riga come `nome [giorni] [S] descrizione`. Le modifiche hanno
effetto immediato.
:::

`WRITE` accetta righe finché non segue `/EX`. `/AB` annulla l’immissione. Un testo può avere fino a 8000 caratteri.

## Modifiche in prova {#trial}

Ciò che potrebbe chiudere fuori il sysop vale via radio dapprima per 10 minuti:

```
=>l 1 db0def >
*** ok, on trial for 10 min: reconnect and enter SYSOP and COMMIT to keep it
```

1. Chiudi la connessione e connetti di nuovo il nodo.
2. Accedi con `SYSOP`.
3. Inserisci `COMMIT` (fino a 4.0.4073 `OK`); la risposta è `*** kept`.

Senza `COMMIT` PaxNet ripristina alla scadenza lo stato precedente. Hanno effetto immediato `SET TIMEOUT`, testi, beacon, vie di ricerca e partner
del convers.

::: since 4.0.4074
| Comando | Effetto |
|---|---|
| `PENDING` | mostra le modifiche in prova come righe da digitare, con il nominativo del sysop, e il tempo rimanente |
| `ROLLBACK` | ripristina subito lo stato precedente, anche senza una nuova connessione |

Se per `ROLLBACK` deve riavviarsi o sparire la porta attraverso cui sei connesso, ciò avviene dopo 10 s; fino ad allora PaxNet non accetta
modifiche in prova.
:::

## Registro {#log}

Accessi e modifiche sono annotati con il nominativo nel registro `paxon-core.log`.
