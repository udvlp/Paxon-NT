Questa pagina descrive PaxNet dal punto di vista di un utente. I comandi seguono il modello di FlexNet.

## Connect e prompt {#prompt}

Connetti il nodo come qualsiasi stazione. Risponde con versione, saluto e il prompt `=>`.

![Un utente al prompt di PaxNet, poi oltre verso DB0DEF](scene:paxnet-prompt)

I comandi si possono abbreviare, maiuscole e minuscole sono equivalenti. In caso di ambiguità vale: `C` = `CONNECT`, `D` = `DESTINATIONS`,
`M` = `MYCALL`, `S` = `STAT`. Una riga vuota fa ricomparire il prompt.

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
| `MAIL` | porta nella [BBS](page:paxnet-mailbox) del nodo, come `BBS` |

Se è disattivata, il nodo risponde `*** unknown command`.
:::

Senza traffico il nodo disconnette dopo il tempo impostato, mai per impostazione predefinita, con `*** Timeout`.
