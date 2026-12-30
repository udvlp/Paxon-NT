Il convers è una conferenza in canali. PaxNet contiene un proprio server convers secondo il protocollo di ppconvers, che si può collegare con
quelli di altri nodi.

## Ingresso {#start}

Al prompt del nodo `CONVERS 7` passa al canale 7; senza numero al canale 0. Sono validi i numeri da 0 a 32767.

![Il canale 7 del convers con partecipanti su due nodi](scene:convers)

- Il testo senza `/` va a tutti sul canale.
- `/personal Anna, Sample City` comunica nome e località; il server ricorda il testo in modo permanente.
- `/quit` termina il convers e riporta al prompt.

I comandi si possono abbreviare. Il timeout di inattività del nodo non vale nel convers.

::: since 4.0.4069
Altri nodi e server disconnettono chi non invia nulla a lungo. Nel convers Paxon invia perciò una riga vuota 25 minuti dopo la tua ultima
riga; non la vedono né gli altri né tu. Nella chat di BPQ non lo fa.
:::

## Canali {#channels}

| Comando | Effetto |
|---|---|
| `/channel 9` | entra nel canale 9 o lo rende quello attuale; gli altri restano |
| `/leave 9` | lascia il canale 9 |
| `/list` | canali con argomento e partecipanti |
| `/topic Antennas` | imposta l’argomento, `/topic @` lo elimina |
| `/invite dl2abc` | invita nel canale attuale |

## Partecipanti {#users}

| Comando | Output |
|---|---|
| `/who` | canali e partecipanti |
| `/who *` | partecipanti del canale attuale, in dettaglio |
| `/who @db0abc` | partecipanti su un server |
| `/online` | tutti i partecipanti, uno per riga |
| `/whois dl2abc` | dati di un partecipante |
| `/notify +dl2abc` | avvisa quando compare la stazione |
| `/filter +dl3abc` | nasconde i suoi messaggi, con `-` li mostra di nuovo |

## Messaggi {#messages}

| Comando | Effetto |
|---|---|
| `/msg dl2abc testo` | messaggio privato |
| `/msg #9 testo` | a un altro canale in cui sei entrato |
| `/query dl2abc` | tutto il resto solo a questa stazione, `/query` lo annulla |
| `/all testo` | a tutti i canali in cui sei entrato |
| `/me takes it down` | descrizione di un’azione |
| `/away dinner` | ti segnala assente, `/away` lo annulla |

I messaggi privati sono privati solo nel convers. Via radio chiunque può leggerli.

## Modi del canale {#modes}

Chi apre un canale dall’1 in su ne è l’operatore. `/mode` mostra i modi, `/mode +pt` li imposta, `/mode -p` li toglie.

| Modo | Significato |
|---|---|
| `p` | ingresso solo su invito |
| `t` | solo gli operatori impostano l’argomento |
| `m` | solo gli operatori scrivono |
| `s` | numero nascosto agli esterni |
| `i` | canale invisibile agli esterni |
| `l` | solo su questo server |

`/mode o dl2abc` nomina un altro operatore.

## Visualizzazione {#display}

| Comando | Effetto |
|---|---|
| `/width 0` | lascia l’a capo al terminale, altrimenti numero di colonne |
| `/charset utf8` | set di caratteri: `iso`, `ibm`, `utf8` o `ascii`; per Paxon è adatto `iso` |
| `/verbose` | mostra o no chi entra ed esce |

::: since 4.0.4066
Paxon mostra allo stesso modo il convers di ogni nodo: il testo di un messaggio inizia sempre dopo 10 caratteri, anche nelle righe
successive e con nominativi brevi.
:::

::: since 4.0.4069
Paxon mostra le tue righe come il server mostra quelle degli altri: con i due punti dopo il nominativo oppure, appena ne arriva una senza,
senza due punti.
:::

## Rete e server {#net}

| Comando | Output |
|---|---|
| `/hosts` | server della rete con latenza e numero dei partecipanti |
| `/hosts db0def` | percorso verso un server |
| `/links` | link di questo server |
| `/sysinfo db0abc` | informazioni del gestore |
| `/time`, `/uptime`, `/version` | ora, tempo di attività e versione del server |
| `/beep` | segnale acustico di prova |
| `/help` | elenco dei comandi |

Quali numeri siano consueti in una rete lo stabiliscono i suoi gestori.
