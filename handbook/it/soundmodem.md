Il soundmodem modula e demodula via software attraverso una scheda audio. HDLC, accesso al canale e layer 2 girano in Paxon; non servono né
un TNC né un altro programma.

| Modalità | Modulazione | Uso |
|---|---|---|
| 1200 bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 bit/s | FSK secondo G3RUH | 70 cm |

::: since 4.0.4070
Sulle HF si aggiunge [Robust Packet](page:soundmodem#robust-packet) a 200 o 600 bit/s. Sostituisce l’AFSK a 300 bit/s: un soundmodem così
impostato continua a funzionare con R300.
:::

## Requisiti {#needs}

- *Ricetrasmettitore con scheda audio USB*: cavo USB.
- *Altre radio*: interfaccia con scheda audio USB e circuito PTT, per esempio Digirig o SignaLink USB, con il cavo adatto.

A 1200 bit/s bastano le prese per altoparlante e microfono. I 9600 bit/s richiedono una presa dati con accesso diretto a discriminatore e
modulatore, senza deenfasi e preenfasi, e una scheda audio con frequenza di campionamento di almeno 38400 Hz.

![Audio in entrambe le direzioni e linea PTT](drawing:sound-card)

## Dispositivi adatti {#hardware}

| Dispositivo | **PTT** |
|---|---|
| Icom IC-705, IC-7300, IC-9700 | `CI-V` tramite il cavo USB |
| Yaesu FT-991A, Kenwood TS-590SG e altri con scheda audio USB | `RTS` o `DTR`, secondo l’impostazione nel menu del ricetrasmettitore |
| SignaLink USB | **nessuno** (VOX nell’interfaccia) |
| Digirig Mobile | `RTS` |
| AIOC per portatili Baofeng, Quansheng e simili | `CM108` |
| Serie DRA e RA-35 di Masters Communications | `CM108` |

Le indicazioni si basano sulla documentazione dei produttori; non tutti i dispositivi sono stati provati con Paxon NT.

## Configurazione {#setup}

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `Soundmodem`.
2. Scegli in **Ingresso (registrazione)** e **Uscita (riproduzione)** la scheda audio dell’interfaccia, non il dispositivo predefinito del
   sistema; altrimenti vanno in onda anche i suoni di sistema.
3. Scegli la **Modalità**.
4. Scegli in **PTT** come si comanda il trasmettitore.
5. Fai clic su **OK** e poi su **Applica**.

![Le proprietà del soundmodem](scene:soundmodem)

## PTT {#ptt}

| **PTT** | Comando |
|---|---|
| **nessuno** | VOX nell’interfaccia o nella radio |
| `RTS`, `DTR` | linea di controllo di una porta seriale, scelta in **Porta PTT** |
| `CM108` | pin GPIO di un chip audio USB della famiglia CM108; di solito **GPIO** 3 |
| `CI-V` | comando CAT ai ricetrasmettitori Icom; indirizzo e baud rate come impostati nel ricetrasmettitore |

CI-V è stato provato con l’IC-9700.

## Livello di ricezione {#receive-level}

La pagina **Ricezione** delle proprietà mostra livello e statistica del demodulatore in funzione:

![Il livello di ricezione è regolato bene](scene:soundmodem-reception)

**Livello di registrazione** valuta il livello («troppo basso», «buono», «saturato»); sotto è indicato se il canale è libero o occupato e
quanti frame sono stati ricevuti, corretti dal FEC e danneggiati. L’elenco dei dispositivi lo mostra in breve.

1. Apri completamente lo squelch. Paxon ricava la DCD dal demodulatore, non dallo squelch.
2. Regola il livello di registrazione in modo che **Ultimo frame** indichi da -20 a -6 dB e **Livello di registrazione** «buono».

Se **Frame danneggiati** cresce molto rispetto a **Frame ricevuti**, l’ingresso è saturato, il livello è troppo basso o il segnale è troppo
debole.

## Waterfall {#waterfall}

::: since 4.0.4070
**Visualizza › Waterfall** mostra lo spettro della registrazione nel tempo, dieci righe al secondo, la più recente in alto:

![Pacchetti di tre stazioni, quella in mezzo è 90 Hz troppo in alto](scene:waterfall)

Le linee tratteggiate segnano il posto del segnale: con Robust Packet le due portanti esterne (1290 e 1710 Hz), con AFSK i due toni.
Sintonizza il ricetrasmettitore in modo che i pacchetti della stazione remota stiano in mezzo. A 9600 bit/s non ci sono linee.

I colori si adattano al rumore. Se la parte superiore dello spettro è sempre scura, a limitare è il filtro del ricetrasmettitore.
:::

::: since 4.0.4071
Le proprie trasmissioni, anche i segnali di prova, appaiono su uno sfondo uniformemente scuro come una stazione forte, qualunque sia il
livello di trasmissione: Paxon mostra ciò che passa alla scheda audio, non il segnale del trasmettitore. Con **Full duplex** prosegue
invece la registrazione.
:::

## Robust Packet {#robust-packet}

::: since 4.0.4070
Robust Packet (RPR) di SCS trasmette AX.25 sulle HF in pacchetti con correzione errori propria: otto portanti da 50 Bd ciascuna tra 1290 e
1710 Hz, codice convoluzionale e interleaver sull’intero pacchetto. Paxon decodifica i pacchetti deboli in modo iterativo (turbo) e segue la
fase di ogni portante su tutti i simboli. Nel rumore basta così un rapporto segnale/rumore di circa −8,5 dB (in 3 kHz) per R300 e di −3 dB
per R600. Il layer 2 resta AX.25.

| **Modalità** | Netto | Beacon, APRS e altri frame UI |
|---|---|---|
| `Robust Packet R300` | 200 bit/s | partono con R300 |
| `Robust Packet R600` | 600 bit/s | partono con R600 |

- In ricezione sono sempre accettate entrambe le velocità.
- Le connessioni iniziano con R300. Poi, in ogni pacchetto, ciascuna stazione raccomanda all’altra la velocità consentita dalla propria
  ricezione; se una risposta manca, si continua con R300. Nel rumore Paxon raccomanda R600 da un rapporto segnale/rumore di circa −1 dB.
- I frame di una connessione condividono un pacchetto: fino a otto, al massimo 300 byte con R300 e 560 con R600.
- **Correzione errori** ed **Enfasi 2200 Hz** qui non valgono.
- Entrambe le stazioni usano la stessa banda laterale, di solito USB. Il centro del segnale è 1500 Hz sopra la frequenza portante indicata
  dal display; il ricevitore compensa uno scostamento fino a 180 Hz. Per la sintonia aiuta il [waterfall](page:soundmodem#waterfall).
- La potenza media è di 3,5 dB sotto la potenza di picco (PEP): 100 W PEP sono in media 45 W. Scegli un livello al quale l’ALC non
  interviene.

Con R300 un pacchetto dura fino a 13 secondi. Riduci **Maxframe (1-7)** a 2 o 3 nella pagina [**AX.25**](page:ax25#page).

Il metodo è stato provato in HF con WinRPR dall’altro lato, non ancora con modem di SCS.
:::

## Livello di trasmissione e deviazione {#transmit-level}

In FM il livello di trasmissione determina la deviazione. I valori indicativi sono da 3 a 3,5 kHz per AFSK a 1200 bit/s con canalizzazione a
25 kHz e circa 3 kHz a 9600 bit/s; con canalizzazione a 12,5 kHz proporzionalmente meno. Una deviazione eccessiva provoca limitazione nel
modulatore e distorsione nella stazione remota.

Senza possibilità di misura inizia con **Livello di trasmissione** 50, riducilo fino al minimo con cui la stazione remota conferma ancora
senza errori, poi sali leggermente. In SSB sulle HF l’ALC non deve intervenire.

Compressore, riduzione del rumore e miglioramenti audio nella radio e nel sistema operativo devono essere disattivati.

::: since 4.0.4074
Un **Livello di trasmissione** modificato ha effetto da **Applica** in poi, anche su un segnale di prova in corso e senza interrompere le
connessioni in corso.
:::

## Livello dei due toni {#emphasis}

A 1200 bit/s tramite la presa per il microfono, il filtro di alcune radio attenua il tono a 2200 Hz più di quello a 1200 Hz. In ricezione
Paxon lo compensa da sé; i modem meno recenti, come quelli con il TCM3105, decodificano male questi segnali. **Enfasi 2200 Hz** vi rimedia
in trasmissione, da -12 a 12 dB; un valore negativo attenua i 2200 Hz. Il più forte dei due toni mantiene il **Livello di trasmissione**,
l’altro si abbassa.

1. Trasmetti con **Calibra** prima `Mark` (1200 Hz), poi `Space` (2200 Hz) e confronta la deviazione.
2. Regola **Enfasi 2200 Hz** in modo che sia circa uguale per entrambi.
3. Poi regola di nuovo il **Livello di trasmissione**.

## Segnali di prova {#test-signals}

**Calibra** nell’elenco dei dispositivi trasmette il segnale scelto per un minuto o fino a **Interrompi**:

- 1200 bit/s: `Mark`, `Space` o l’alternanza tra i due,
- 9600 bit/s: toni alternati o test errori di bit. Gli errori di bit li conta una stazione remota con Paxon NT nella pagina **Ricezione**.

::: since 4.0.4070
Con Robust Packet i toni alternati trasmettono tutte e otto le portanti con la stessa modulazione dei pacchetti, per regolare l’ALC.
:::

## Altri parametri {#settings}

| Impostazione | Significato |
|---|---|
| **Correzione errori** | FEC dei frame trasmessi. **nessuna**: AX.25 puro. `FX.25`: byte di controllo Reed-Solomon che i ricevitori meno recenti ignorano. `IL2P`: decodificabile solo da stazioni IL2P, con o senza CRC. In ricezione sono sempre accettati tutti e tre. |
| **Canale** | canale sinistro o destro della scheda audio |
| **TXDELAY** | ritardo tra il comando del PTT e il primo frame in unità di 10 ms; 30 equivale a 300 ms |
| **Persistenza**, **Slottime** | accesso al canale con p-persistence; slottime in unità di 10 ms |

## Più soundmodem su una scheda audio {#shared}

*Due radio*
:   Una sul **Canale** sinistro, una sul destro, ciascuna con il proprio PTT, per esempio `RTS` e `DTR` della stessa porta seriale.

*1200 e 9600 bit/s su una sola radio*
:   Scegli per entrambi gli stessi dispositivi audio, gli stessi canali e lo stesso PTT. In tal caso si attendono a vicenda; mentre uno
    trasmette, l’altro non trasmette e non riceve.

## Risoluzione dei problemi {#trouble}

«Dispositivo audio … non trovato»
:   L’interfaccia manca o, dopo essere stata ricollegata, ha un altro nome. Selezionala di nuovo.

Nessun livello di ricezione
:   Ingresso sbagliato, oppure il sistema operativo nega l’accesso al microfono. L’autorizzazione si trova sia su macOS sia su Windows in
    «Privacy e sicurezza».

Il trasmettitore non va in trasmissione
:   Controlla il tipo di **PTT** e la porta. Su Linux `CM108` richiede il permesso di scrittura su `/dev/hidraw*`, una porta seriale il
    gruppo [`dialout`](page:devices#serial-ports).

Il trasmettitore va in trasmissione, la stazione remota non risponde
:   Di solito la deviazione è eccessiva o il TXDELAY troppo breve. Riduci il **Livello di trasmissione** e aumenta il **TXDELAY**.
