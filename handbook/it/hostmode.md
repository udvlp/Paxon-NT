Con l’hostmode WA8DED il layer 2 gira nel TNC: è il TNC a stabilire le connessioni, confermare e ripetere. Paxon scambia con esso solo comandi
e dati utente.

## Hostmode, 6PACK o KISS {#or-kiss}

| | Hostmode | [6PACK](page:sixpack), [KISS](page:kiss) |
|---|---|---|
| Layer 2 | nel TNC | in Paxon |
| connessioni contemporanee | limitate dai canali del TNC | limitate dai canali in Paxon |
| parametri AX.25, AX.25 2.2 | secondo il firmware, tramite i suoi comandi | pagina [**AX.25**](page:ax25) del dispositivo |
| [Ispettore del collegamento](page:ax25#inspector) | limitato | completo |

È preferibile 6PACK, altrimenti KISS. «The Firmware» supporta hostmode e KISS; 6PACK richiede un [firmware
apposito](page:sixpack#hardware).

## Dispositivi adatti {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC2, per esempio TNC2C e TNC2H | con «The Firmware» o firmware WA8DED nell’EPROM |
| TNC3, per esempio TNC3S | hostmode nel firmware originale |
| DR-9400, DR-7x00, PTC-II (SCS) | tipo di dispositivo proprio `SCS PACTOR/PR`, vedi [PACTOR con i modem SCS](page:pactor) |
| SCS Tracker e DSP TNC | via USB come porta seriale |

Le indicazioni si basano sulla documentazione dei produttori; non tutti i dispositivi sono stati provati con Paxon NT.

Non sono adatti i TNC con un host mode proprietario come Kantronics KPC-3 e KAM o AEA PK-232. Usali con [KISS](page:kiss).

## Requisiti {#needs}

- TNC con hostmode WA8DED; il firmware TAPR del TNC2 non lo supporta,
- porta seriale o adattatore USB,
- il baud rate del terminale del TNC, di solito 9600 o 38400.

## Configurazione {#setup}

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `Hostmode`.
2. Scegli [**Porta**](page:devices#serial-ports) e **Baud rate**; il valore predefinito è 38400 baud.
3. Fai clic su **OK** e poi su **Applica**.

Paxon porta il TNC in hostmode e imposta sui suoi canali i nominativi propri. Lo stato passa da «Passaggio in hostmode» a **Pronto**.

## Inizializzazione {#init}

**Inizializzazione** contiene i comandi inviati all’apertura, **Deinizializzazione** quelli inviati alla chiusura; un comando per riga, senza
`Esc` iniziale. Esempi per «The Firmware»:

| Riga | Significato |
|---|---|
| `T 25` | TXDELAY 250 ms |
| `P 63` | persistenza |
| `W 10` | slottime 100 ms |
| `O 4` | Maxframe 4 |

Paxon salta i comandi che iniziano con `C`, `D`, `I`, `M`, `Q` e `Y`, perché gestisce da sé connessioni, nominativi, monitor e numero dei
canali. Le risposte del TNC sono nel monitor.

## Verifica {#check}

Il [monitor](page:monitor) mostra solo ciò che il TNC segnala in hostmode. Secondo il firmware mancano i frame con un layer 3 diverso dal
testo.

## Risoluzione dei problemi {#trouble}

«Il TNC non risponde»
:   Controlla alimentazione, cavo e baud rate; nel TNC2 si imposta con i DIP switch.

«Passaggio in hostmode» rimane fisso
:   Il firmware non conosce l’hostmode, oppure il TNC è ancora in modo KISS. Spegnilo e riaccendilo, oppure usalo come dispositivo
    [KISS](page:kiss).

Le connessioni in entrata vengono rifiutate nonostante canali liberi in Paxon
:   I canali del TNC sono occupati; i firmware meno recenti ne hanno spesso solo quattro.
