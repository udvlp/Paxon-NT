Paxon tiene un elenco di tutte le stazioni ascoltate e ricostruisce dai frame sul canale il testo delle connessioni altrui.

## Stazioni ascoltate {#heard}

`F12` mostra l’elenco sotto il monitor, per prima la stazione ascoltata più di recente:

![L’elenco delle stazioni ascoltate](scene:heard)

| Colonna | Significato |
|---|---|
| **Ascoltata** | ora, per le voci meno recenti con la data |
| **Canale** | canale radio |
| **Percorso** | **diretto** o i digipeater attraversati |
| **Frame** | numero dei frame ricevuti |
| **Segnale** | livello e qualità dell’ultimo frame, con il soundmodem e con AXUDP versione 2 (qui dal ricevitore remoto) |

Un doppio clic apre **Connetti** con nominativo, percorso di digipeater invertito e canale radio. La connessione occupa il primo canale
libero.

**diretto** dice solo che ricevi la stazione senza digipeater; il percorso inverso può essere peggiore.

## Seguire le connessioni {#follow}

**Visualizza › Segui una connessione** ricompone il testo di entrambe le direzioni nell’ordine giusto ed elimina le ripetizioni:

![DL2ABC-7 legge nella BBS DB0ABC](scene:follow)

La finestra mostra dapprima la connessione più recente, compresi i frame già ricevuti; le altre si scelgono in **Connessione**. I frame non
ricevuti sono segnalati con «qui mancano dei frame».

Dal monitor, **Segui una connessione** nel menu contestuale di un frame apre la finestra per la sua connessione.

::: tip
AX.25 trasmette in chiaro. Anche le tue connessioni possono essere seguite in questo modo da ogni stazione a portata radio.
:::
