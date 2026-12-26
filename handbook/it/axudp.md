AXUDP trasporta frame AX.25 in datagrammi UDP via Internet o HAMNET. Ogni dispositivo costituisce un collegamento verso una stazione remota, di
norma un digipeater.

## Stazioni remote adatte {#hardware}

| Software della stazione remota | Nota |
|---|---|
| (X)NET | provato con 1.39 |
| LinBPQ e BPQ32 | provato; voce presso il gestore con `MAP` |
| FlexNet32 | provato, con il driver AXUDP |
| `ax25ipd` su Linux | |
| Paxon NT e Paxon 3 | collegamento diretto tra due terminali |

## Requisiti {#needs}

Il gestore della stazione remota deve inserire il collegamento dalla sua parte. Vanno scambiati:

| Dati della stazione remota | Dati tuoi |
|---|---|
| indirizzo, per esempio `axudp.example.org` | nominativo con SSID |
| porta UDP, di solito 10093 | porta UDP, se richiesta |
| | indirizzo fisso o nome DNS dinamico, se richiesto |

Molti digipeater apprendono da sé l’indirizzo del mittente; in tal caso il proprio indirizzo non serve.

## Configurazione {#setup}

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `AXUDP`.
2. Inserisci in **Stazione remota (indirizzo o nome)** indirizzo e porta.
3. La porta locale resta 10093, se non è stato concordato altro.
4. Come nome inserisci il nominativo del digipeater; compare nella finestra di dialogo **Connetti**.
5. Fai clic su **OK** e poi su **Applica**.

![Le proprietà di un dispositivo AXUDP](scene:axudp)

## Router e firewall {#router}

Paxon invia ogni 25 secondi un datagramma vuoto per mantenere attiva l’associazione NAT nel router. Per le connessioni in uscita di norma
basta.

![Due computer dietro router, e dove va inserito quale indirizzo](drawing:axudp)

Se la stazione remota deve poterti raggiungere in qualsiasi momento, nel router serve un inoltro della porta UDP 10093 al computer, oltre a
una regola che la ammetta nel firewall di quest’ultimo.

## Più stazioni remote {#several}

Ogni stazione remota riceve un proprio dispositivo. Tutti possono usare la stessa porta locale; vengono distinti in base all’indirizzo del
mittente.

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Porta UDP remota** | porta di destinazione |
| **Porta UDP locale** | porta di ricezione, da inserire presso la stazione remota come porta di destinazione; sotto 1024 (per esempio 93) su Linux serve un [permesso](page:ipkiss#rights) |
| **Intervallo keepalive in secondi (0 = off)** | intervallo dei datagrammi vuoti che mantengono attiva l’associazione NAT |

## Risoluzione dei problemi {#trouble}

**Pronto**, ma nessuna risposta
:   Lo stato dice solo che il socket è aperto. Se il monitor mostra soltanto frame trasmessi, presso la stazione remota manca la voce, oppure
    indirizzo e porta lì non sono corretti.

«Indirizzo … non trovato»
:   Il nome non si può risolvere: controlla la grafia o l’accesso alla rete.

«un altro dispositivo ha già la stazione remota …»
:   Due dispositivi hanno la stessa stazione remota e la stessa porta locale.

«Datagrammi scartati per checksum (FCS) errato»
:   Alla porta arrivano dati che non sono AXUDP. Se capita di rado, non è un problema.

::: warning
AXUDP non prevede autenticazione. Paxon accetta solo datagrammi dall’indirizzo inserito, ma gli indirizzi mittente si possono falsificare.
:::
