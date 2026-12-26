Un partner è il server convers di un altro nodo. Tramite il link i due server si scambiano partecipanti, argomenti e testi di tutti i canali.

![Tre server collegati e una seconda via che creerebbe un loop](drawing:convers)

## Inserire i partner {#add}

Concorda il link con il gestore dell’altro lato e inseriscilo in **Strumenti › PaxNet** nella pagina **Convers**, una riga per partner:

![Due partner, uno via AX.25 e uno via TCP](scene:convers-partners)

| Riga | Link |
|---|---|
| `DB0ABC` | via AX.25, PaxNet sceglie il percorso come per un connect |
| `2:DB0NET DB0DIG` | sulla porta 2 tramite il digipeater DB0DIG |
| `convers.example.org:3600` | via TCP; senza indicazione della porta 3600 |

Il sysop inserisce i partner anche nel convers: `/links + 2:DB0ABC` e `/links - DB0ABC`.

## Nominativo del link {#call}

Tra vicini diretti esiste già la connessione per FlexNet o NET/ROM. Per il convers è necessaria una seconda coppia di nominativi: PaxNet usa
l’SSID libero più alto del suo intervallo. **SSID da** e **a** devono quindi comprendere almeno due SSID. L’altro lato vede il connect da questo
nominativo.

## Altro lato {#other-side}

| Software | Voce |
|---|---|
| PaxNet | DB0XYZ come partner; entrambi i lati chiamano, il secondo link viene eliminato |
| (X)NET | DB0XYZ come link nel server convers; provato via AX.25 in entrambe le direzioni |
| conversd | server `db0xyz` come link consentito; provato via TCP |

Via TCP è sempre PaxNet a stabilire la connessione; esso stesso non ne accetta. Due nodi con PaxNet si collegano perciò via AX.25, per esempio
su un collegamento AXUDP. Il nome del server è il nominativo in lettere minuscole.

## Struttura della rete {#topology}

Tra due server può esserci una sola via. Se PaxNet riconosce un loop, chiude il link e lo ritenta solo dopo 30 minuti. Una via di riserva non si
può quindi inserire in parallelo; in caso di guasto modifica la riga.

## Comportamento {#behaviour}

- PaxNet chiama un partner 15 secondi dopo l’avvio, con AX.25 uno dei due lati solo dopo 75 secondi, affinché i connect non si incrocino.
- Dopo un insuccesso il tentativo successivo segue dopo 75 secondi; l’intervallo raddoppia fino a un’ora.
- I partner sono ammessi indipendentemente da **Gli utenti possono connettersi**.
- I link via TCP vengono ristabiliti dopo un riavvio.

## Risoluzione dei problemi {#trouble}

`/links` mostra lo stato dei link, al sysop anche i partner senza link.

Il link non viene stabilito
:   Controlla il percorso con un connect dal prompt al partner. Via TCP è possibile che l’altro lato blocchi un server sconosciuto.

Il partner compare come utente al prompt
:   Da un lato manca la voce.

Con un vicino diretto il link non si forma
:   PaxNet ha un solo SSID, oppure tutti gli altri sono occupati con `LOCAL`.

Il link si chiude dopo poco tempo, poi 30 minuti di pausa
:   Esiste una seconda via verso lo stesso server. `/hosts db0abc` la mostra.
