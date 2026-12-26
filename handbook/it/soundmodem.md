Il soundmodem modula e demodula via software attraverso una scheda audio. HDLC, accesso al canale e layer 2 girano in Paxon; non servono né
un TNC né un altro programma.

| Modalità | Modulazione | Uso |
|---|---|---|
| 300 bit/s | AFSK, 1600/1800 Hz | HF |
| 1200 bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 bit/s | FSK secondo G3RUH | 70 cm |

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

## Livello di trasmissione e deviazione {#transmit-level}

In FM il livello di trasmissione determina la deviazione. I valori indicativi sono da 3 a 3,5 kHz per AFSK a 1200 bit/s con canalizzazione a
25 kHz e circa 3 kHz a 9600 bit/s; con canalizzazione a 12,5 kHz proporzionalmente meno. Una deviazione eccessiva provoca limitazione nel
modulatore e distorsione nella stazione remota.

Senza possibilità di misura inizia con **Livello di trasmissione** 50, riducilo fino al minimo con cui la stazione remota conferma ancora
senza errori, poi sali leggermente. In SSB sulle HF l’ALC non deve intervenire.

Compressore, riduzione del rumore e miglioramenti audio nella radio e nel sistema operativo devono essere disattivati.

## Segnali di prova {#test-signals}

**Calibra** nell’elenco dei dispositivi trasmette il segnale scelto per un minuto o fino a **Interrompi**:

- 300 e 1200 bit/s: `Mark`, `Space` o l’alternanza tra i due,
- 9600 bit/s: toni alternati o test errori di bit. Gli errori di bit li conta una stazione remota con Paxon NT nella pagina **Ricezione**.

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
