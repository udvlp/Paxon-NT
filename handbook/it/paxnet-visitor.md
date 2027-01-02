Questa pagina descrive PaxNet dal punto di vista di un utente. I comandi seguono il modello di FlexNet.

## Connect e prompt {#prompt}

Connetti il nodo come qualsiasi stazione. Risponde con versione, saluto e il prompt `=>`.

![Un utente al prompt di PaxNet, poi oltre verso DB0DEF](scene:paxnet-prompt)

I comandi si possono abbreviare, maiuscole e minuscole sono equivalenti. In caso di ambiguità vale: `C` = `CONNECT`, `D` = `DESTINATIONS`,
`M` = `MAILBOX`, `MY` = `MYCALL`, `MH` = `MHEARD`, `S` = `STAT`. Una riga vuota fa ricomparire il prompt.

::: since 4.0.4070
Il prompt, il [convers](page:convers) e la [BBS](page:paxnet-mailbox) rispondono nella stessa forma:

- I messaggi iniziano con `*** `, in minuscolo e senza punto. Un errore di sintassi indica la sintassi,
  `*** usage: CONVERS [channel]`, una parola sconosciuta rimanda all’aiuto: `*** unknown command XYZ, H for help`.
- Prima di ogni prompt c’è una riga vuota, e le risposte di più righe stanno tra righe vuote.
- Ciò che arriva senza essere stato chiesto (`TALK`, nuova posta, una risposta tardiva di `FIND`) sta a sé tra righe vuote; poi segue di
  nuovo il prompt.
- Le date si scrivono `24.12.26 14:05`, le durate `5m`, `4h05m` o `3d04h`.
- `HELP` scrive in maiuscolo le lettere di ogni comando che bastano: `MHeard`, `SETSearch`.
- Una riga vuota interrompe un’uscita ancora in corso.

Le parole delle altre parti valgono anche qui, scritte per intero: `BYE` e `EXIT` come `QUIT`, `MSG` come `TALK`, `WHO` come `USERS`. Una
`/` davanti a un comando non disturba: `/quit`, `/help`, `/who`.
:::

## Connettere oltre {#connect}

| Immissione | Effetto |
|---|---|
| `C DB0DEF` | connect a DB0DEF, PaxNet sceglie il percorso |
| `C DB0DEF-5` | con SSID |
| `C 2:DL2ABC` | direttamente sulla porta 2 |
| `C 2:DL2ABC DB0DIG` | sulla porta 2 tramite il digipeater DB0DIG |
| `C GIESS` | nodo NET/ROM tramite il suo alias |
| `C -8` | lo stesso nominativo del nodo, SSID 8 |

::: since 4.0.4060
Il gestore può creare [comandi propri](page:paxnet-setup#commands) che collegano a una determinata stazione, ad esempio `DX` al DX-Cluster.
`HELP` li elenca.
:::

Senza indicazione della porta PaxNet cerca il percorso in quest’ordine: destinazioni di FlexNet, nodi di NET/ROM, infine stazioni ascoltate.

Durante `link setup...` qualsiasi immissione interrompe la connessione in corso. Se la destinazione si disconnette, sei di nuovo al prompt:

```
=>c db0net
link setup...
*** connected to DB0NET
...
*** reconnected to DB0XYZ

=>
```

| Messaggio | Causa |
|---|---|
| `*** failure with` | nessuna risposta dalla destinazione |
| `*** busy from` | la destinazione rifiuta il connect |
| `*** can't route` | nessun percorso noto |
| `*** no such port` | numero di porta sconosciuto, vedi `PARMS` |
| `*** loop detected` | la destinazione è il nodo stesso, il proprio nominativo, o il percorso torna indietro |
| `*** too many digis` | più di sei digipeater; due degli otto campi li occupa il nodo |
| `Link failure with` | la connessione con la destinazione è caduta |

## Destinazioni e percorsi {#destinations}

| Comando | Output |
|---|---|
| `DEST` | tutte le destinazioni di FlexNet con intervallo di SSID e latenza in 1/10 s |
| `DEST DB0*` | selezione, `*` e `?` come caratteri jolly |
| `DEST < DB0ABC` | destinazioni tramite il vicino DB0ABC |
| `DEST DB0DEF` | latenza e percorso verso DB0DEF |
| `DEST DB0DEF *` | latenza tramite ogni vicino |
| `DEST > DB0DEF` | percorso con le latenze delle singole tratte |
| `NODES` | nodi di NET/ROM; con `*` in dettaglio |
| `NODES DB0NET` | percorso verso un nodo e ritorno |
| `LINKS` | vicini con protocollo, numero delle destinazioni, costo, latenza e stato |

```
=>dest db0def
*** DB0DEF (0-3) T=2
*** route: DB0XYZ DB0ABC DB0DEF
```

Il percorso arriva poco dopo la prima riga, perché lo completano i nodi lungo la via.

## Trovare stazioni {#stations}

| Comando | Output |
|---|---|
| `MHEARD` | ultime stazioni ascoltate, al massimo 25 |
| `MHEARD 1 DL*` | solo porta 1, solo nominativi corrispondenti |
| `USERS` | connessioni attraverso il nodo |
| `FIND DL2ABC` | cerca una stazione |

`FIND` guarda prima tra le connessioni del nodo, nel convers e tra le destinazioni: `*** DL2ABC is connected on port 19`. Se la stazione non è
lì, il nodo la chiama sulle sue vie di ricerca per un massimo di 35 secondi. La risposta indica la porta e
il digipeater a cui si trova la stazione, `*** DL2ABC found on port 1 via DB0ABC`, oppure quando è stata ascoltata l’ultima volta. Una riga vuota
termina la ricerca.

::: since 4.0.4061
Il convers elenca le stazioni senza SSID. Con un SSID, `FIND DL2ABC-7`, il nodo continua perciò a cercare e nomina il convers solo se
non trova la stazione: `*** DL2ABC-7 not found, DL2ABC is in the convers at db0abc`.
:::

::: since 4.0.4060
| Comando | Output |
|---|---|
| `SETSEARCH` | vie di ricerca di `FIND`; il sysop le modifica con `WRITE S` |
:::

::: since 4.0.4064
| Comando | Output |
|---|---|
| `FIND DL2ABC DB0ABC` | cerca la stazione solo presso DB0ABC; il nodo trova la via come con `CONNECT` |
:::

## Altri comandi {#others}

| Comando | Output |
|---|---|
| `CONVERS 7` | passa al [convers](page:convers), qui sul canale 7 |
| `INFO`, `AKTUELL` | testi del gestore |
| `PARMS` | porte con nome, tipo, connessioni, frame e quantità di dati |
| `STAT` | tempo di attività e contatori del nodo |
| `BEACONS` | beacon del nodo |
| `MYCALL` | nominativo del nodo |
| `VERSION` | versione, sistema e copyright |
| `SYSOP` | accesso del [sysop](page:paxnet-sysop) |
| `HELP` | elenco dei comandi o testo del gestore |
| `QUIT` | disconnessione |

::: since 4.0.4063
| Comando | Output |
|---|---|
| `HELP FIND` | dettagli su un comando, in inglese; anche abbreviato (`H F`) e per i comandi propri del gestore |

Il nodo spiega i comandi del sysop solo dopo l’accesso.
:::

::: since 4.0.4065
| Comando | Output |
|---|---|
| `LINKS *` | da quanto tempo ogni link è attivo e le sue ultime 16 latenze in 1/10 s, la più recente per prima |
| `PARMS` | mostra `down` al posto del numero di connessioni per una porta guasta |
| `PARMS *` | frame I per porta: inviati e ripetuti, quota senza ripetizione, ricevuti e ricevuti di nuovo, link caduti |
| `TALK DL2ABC Ciao` | invia una riga a DL2ABC; senza SSID a tutti gli SSID |

`TALK` raggiunge le stazioni al prompt e nel convers. Una stazione connessa oltre non riceve nulla, perché la riga non disturbi i suoi dati.
:::

::: since 4.0.4069
| Comando | Output |
|---|---|
| `MAILBOX` | porta nella [BBS](page:paxnet-mailbox) del nodo, come `BBS` |

Se è disattivata, il nodo risponde `*** unknown command`.
:::

::: since 4.0.4070
| Comando | Effetto |
|---|---|
| `WIDTH 40` | colonne del tuo schermo; sotto 80 il nodo spezza le sue risposte agli spazi, con `0` mai |
| `CHARSET utf8` | set di caratteri del tuo schermo: `iso`, `ibm`, `utf8` o `ascii`; in esso arrivano le righe di `TALK` |

Senza valore entrambi mostrano ciò che vale, `SET` li mostra tutti e due. Valgono anche nel [convers](page:convers#display) e per le liste
della [BBS](page:paxnet-mailbox#others); il nodo li ricorda per ogni nominativo.

`TALK` arriva come `*** talk from DL2ABC: Ciao`. Il nodo si congeda con `73 de DB0XYZ`.
:::

::: since 4.0.4074
| Comando | Effetto |
|---|---|
| `LOGIN` | accesso con password su una porta che lo richiede, per esempio all’[accesso utenti AXUDP](page:paxnet-ports#login) |

Fino ad allora il nodo vi risponde `*** LOGIN first` a `CONNECT`, `CONVERS`, `MAILBOX`, `TALK`, `FIND`, `WIDTH`, `CHARSET`, `SYSOP` e ai comandi
propri del gestore. La password te la dà il sysop. La richiesta è quella di [`SYSOP`](page:paxnet-sysop#login); Paxon risponde da solo se per
il nodo è inserita una password di tipo **Utente** con il metodo `BayCom`, vedi [Password](page:passwords).
:::

Senza traffico il nodo disconnette dopo il tempo impostato, mai per impostazione predefinita, con `*** timeout`.
