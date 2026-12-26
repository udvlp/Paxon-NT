Più connessioni, percorsi via digipeater, scelta del canale radio e dell’SSID, comportamento all’uscita dal programma.

## Canali {#channels}

Ogni connessione occupa un *canale* della barra sotto l’area di input. I tasti da `F1` a `F10` scelgono i canali da 1 a 10, con `Maiusc`
quelli da 11 a 20, con `Ctrl` quelli da 21 a 30.

Un foglio giallo segnala testo non letto. Il testo di un canale rimane dopo la disconnessione.

I canali predefiniti sono otto, il massimo è 40: **Strumenti › Impostazioni › Generale**, campo **Canali**. **Righe** stabilisce quanto testo
viene conservato per canale.

## Stazione e percorso {#path}

Nella finestra di dialogo **Connetti**, in **Stazione** si scrive prima la destinazione, poi il percorso di digipeater:

| Immissione | Significato |
|---|---|
| `DB0XYZ` | diretto |
| `DB0ABC DB0XYZ` | `DB0ABC` via `DB0XYZ` |
| `DL2ABC-7 DB0XYZ DB0ABC` | via `DB0XYZ`, poi `DB0ABC` |

I digipeater sono nell’ordine in cui il frame li attraversa. Ne sono ammessi fino a otto; in mezzo può stare `via`.

![Un percorso tramite un digipeater e uno attraverso la rete dei digipeater](drawing:path)

Con il digipeating lungo il percorso la conferma è end-to-end: se un frame si perde in una tratta, il mittente lo ripete su tutto il percorso.
I digipeater con funzioni di rete (FlexNet, NET/ROM, (X)NET, BPQ) proteggono ogni tratta singolarmente. In quel caso connettiti al digipeater
più vicino e prosegui con `c DB0ABC`.

L’elenco del campo contiene le ultime stazioni chiamate con il rispettivo canale radio.

## Canale radio {#ports}

In **Canali** la finestra di dialogo elenca tutti i [dispositivi](page:devices) pronti. In questo manuale si chiamano *canali radio*, per
distinguerli dai canali della barra. Dalla tastiera si scelgono con i tasti da `F1` a `F12`.

![La finestra di dialogo «Connetti»](scene:connect)

## Nominativo proprio e SSID {#my-call}

**Nominativo proprio** contiene tutti i nominativi con gli SSID abilitati. Le connessioni con la stessa stazione remota sullo stesso canale
radio si distinguono solo per il nominativo proprio; Paxon propone quindi un SSID libero.

## Disconnessione {#disconnect}

**Connessione › Disconnetti** trasmette `DISC` e attende la conferma (**Disconnessione...**). Un secondo **Disconnetti** libera subito il
canale.

Se la stazione remota non risponde più, esauriti i tentativi Paxon segnala «Errore di connessione» e libera il canale. Il numero e la durata
minima sono tra i [parametri AX.25](page:ax25#page).

## Uscita con connessioni aperte {#quit}

**Continua in background**
:   La finestra si chiude, le connessioni restano. Alla riapertura le console contengono anche il testo ricevuto nel frattempo.

**Esci**
:   Il programma termina e salva lo stato delle connessioni. Al prossimo avvio le riprende, se la stazione remota non le ha già
    abbandonate.

## Riga di comando {#keys}

`Esc` apre una riga di comando: `c DB0XYZ` stabilisce una connessione, `d` la chiude. Tutti i tasti sono in
[Tasti, file, riga di comando](page:reference).
