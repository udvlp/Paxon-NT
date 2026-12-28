Una stazione senza un proprio protocollo di rete, per esempio una BBS, si inserisce come vicino locale. PaxNet la annuncia nella rete e le
inoltra i connect.

![Connect a DB0XYZ e alla BBS DB0XYZ-8](drawing:paxnet-mailbox)

## BBS con nominativo proprio {#own-call}

La riga nella pagina **Vicini** indica porta, nominativo e `LOCAL`:

```
1 DB0MBX-8 LOCAL
```

Gli utenti raggiungono la BBS al prompt con `C DB0MBX-8`. I vicini FlexNet la ricevono come destinazione con costo 20. Se occupa più SSID, il
più alto si aggiunge in fondo: `1 DB0MBX-8 LOCAL 9` comprende 8 e 9.

## BBS con un SSID del nodo {#own-ssid}

Una BBS può anche ricevere un SSID dell’intervallo di PaxNet:

```
1 DB0XYZ-8 LOCAL
```

- I connect a DB0XYZ-8 vanno alla BBS da tutta la rete, al prompt basta `C -8`.
- Se lascia quattro SABM senza risposta, tace per 20 secondi o rifiuta, PaxNet accoglie il chiamante al prompt. Via AXUDP bastano circa
  4 secondi. Per tre minuti gli altri chiamanti vanno direttamente lì, a meno che la BBS non si senta di nuovo.
- I vicini non ricevono una destinazione aggiuntiva, perché l’SSID appartiene già al nodo.
- Almeno un SSID deve restare a PaxNet stesso.

## Caratteri di FlexNet {#signs}

::: since 4.0.4062
Al posto di `LOCAL` bastano i caratteri di FlexNet alla fine della riga; l’SSID più alto va prima: `1 DB0MBX-8 9 $`. In nessuno di questi casi
PaxNet misura la latenza.

| Riga | Effetto |
|---|---|
| `1 DB0MBX-8 $` | come `1 DB0MBX-8 LOCAL` |
| `1 DB0ABC-9 #` | lo stesso, ma solo il sysop vede la stazione in `LINKS`, `DESTINATIONS` e `FIND` |

Una stazione con `#`, per esempio un terminale di servizio, resta raggiungibile da chiunque ne conosca il nominativo. Ai vicini viene
annunciata; con `1 DB0ABC-9 LOCAL )` nemmeno questo.
:::

::: since 4.0.4063
Con `@` PaxNet controlla di continuo se la stazione c’è: `1 DB0MBX-8 @`. Le invia un SABM ogni tre minuti, dopo un fallimento ogni minuto.
Come risposta basta UA o DM; dopo UA PaxNet si disconnette subito con DISC. `LINKS` mostra la latenza misurata in 1/10 s, per esempio `3/-`,
che è anche il costo della destinazione.

- Se la stazione non risponde, nessun chiamante aspetta più: con un SSID del nodo riceve subito il prompt, con un nominativo proprio della
  stazione un rifiuto. I vicini vengono a sapere che la destinazione manca.
- Appena PaxNet sente di nuovo la stazione, ripete il controllo.
- La BBS può bloccare il nominativo del nodo, purché rifiuti il connect con DM.
:::

## Collegamento con la BBS {#link}

| BBS | Collegamento |
|---|---|
| su un altro computer | AXUDP |
| sullo stesso computer | AXUDP su `127.0.0.1` con due porte UDP diverse |
| dietro un TNC | KISS o 6PACK su una porta seriale |

Su questo collegamento non togliere **Gli utenti possono connettersi** se la BBS stessa effettua connect attraverso PaxNet, per esempio per lo
store and forward. Per il nodo è un utente.

## Terminale del gestore {#terminal}

I nominativi propri di Paxon sono raggiungibili tramite il canale «PaxNet»: un utente connette al prompt `C DL1ABC`, il connect compare nel
terminale. Non occorre inserire alcuna riga.

## Risoluzione dei problemi {#trouble}

Al posto della BBS risponde il prompt
:   La BBS non ha accettato il connect. Controlla il collegamento con un connect dal terminale e il numero di porta nella riga.

La BBS non può connettersi attraverso PaxNet
:   Sul canale manca **Gli utenti possono connettersi**, oppure **Connessioni per stazione** è troppo basso.
