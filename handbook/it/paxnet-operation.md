Questa pagina tratta sorveglianza, beacon, blocchi e riavvii del nodo.

## Stato di PaxNet {#status}

**Visualizza › Stato di PaxNet** mostra il nodo in funzione, anche quello di un altro computer.

![I vicini nella finestra Stato di PaxNet](scene:paxnet-status)

| Pagina | Contenuto | Azione |
|---|---|---|
| **Vicini** | stato, latenza in entrambe le direzioni, costo, numero delle destinazioni | **Ristabilisci** reimposta il link |
| **Destinazioni** | tutti i nodi e le stazioni raggiungibili con costo e vicino | **Cerca** filtra per nominativo o alias |
| **Connessioni** | utenti al prompt e connessioni in transito | **Disconnetti** chiude una connessione |

I costi di FlexNet e INP3 sono latenze in 1/10 s, più piccolo è meglio. Con NET/ROM è indicata la qualità con `Q`, più grande è meglio.

::: since 4.0.4069
Con la [BBS](page:paxnet-mailbox) attivata, la riga sopra le pagine indica il numero dei messaggi, quello dei non letti e la dimensione.
:::

## Beacon {#beacons}

I beacon del nodo si trovano in **Connessione › Beacon**: scegli come nominativo quello di PaxNet. Restano fermi finché PaxNet è disattivato.
Testo, intervallo e variabili sono descritti in [Beacon e APRS](page:beacon-aprs).

Via radio il sysop li modifica con `WRITE B`, per riga `minuti porta destinazione [digipeater] :testo`:

```
30 1 QST :PaxNet DB0XYZ, JO40AA
```

`*` al posto del numero di porta trasmette su tutti i canali del nodo. `BEACONS` mostra l’elenco a ogni utente.

## Lista di blocco {#blocked}

La pagina **Blocco** in **Strumenti › PaxNet** contiene per riga `[porta:]modello [connessioni]`:

| Riga | Effetto |
|---|---|
| `DL1ABC` | bloccato, tutti gli SSID, tutte le porte |
| `1:DL1ABC` | bloccato sulla porta 1 |
| `2:DL* 3` | al massimo tre connessioni per stazione sulla porta 2 |
| `N0CALL*` | tutti i nominativi con questo inizio |

Il nominativo si scrive senza SSID. Vale la prima riga corrispondente. I vicini inseriti non ne sono interessati.

## Riavvio {#restart}

Alla chiusura PaxNet salva vicini, utenti e connessioni in transito e li riprende dopo l’avvio, se non sono trascorsi più di 15 minuti. Le
stazioni notano solo una pausa. Ciò vale anche per gli aggiornamenti.

I link convers via TCP vengono ristabiliti, gli altri solo se dopo un aggiornamento cambia la versione che PaxNet annuncia nel convers
(`pax-4.0`, senza l’ultimo numero). Solo così i partner vengono a conoscenza di quella nuova. Dopo un arresto anomalo o un’interruzione di
corrente tutte le connessioni sono perse.

## Registro {#log}

`paxon-core.log` nella cartella dei dati contiene i cambi di stato di porte e vicini, gli accessi e le modifiche del sysop. Su Linux con
systemd si trova anche nel journal.

## Backup {#backup}

Le impostazioni di PaxNet fanno parte del [backup](page:backup). La password sysop è compresa solo se vengono incluse le password.

## Risoluzione dei problemi {#trouble}

Dopo l’uscita dalla sessione il nodo non continua
:   Paxon termina con la sessione. Per il funzionamento continuo è necessario il [servizio](page:without-window#system-service).

**Stato di PaxNet** manca nel menu
:   PaxNet è disattivato.

Un utente blocca il canale
:   Disconnettilo in **Connessioni** e limitalo nella lista di blocco.
