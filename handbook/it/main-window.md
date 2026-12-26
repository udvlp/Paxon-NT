La finestra principale durante una connessione con `DB0XYZ`:

![La finestra principale durante una connessione con DB0XYZ](scene:main-connected#marks)

1. *Barra dei menu*
2. *Computer e dispositivi*: il computer su cui lavora Paxon, accanto l’icona dell’antenna con lo stato dei dispositivi
3. *Barra dei comandi*
4. *Console* del canale selezionato
5. *Area di input*
6. *Barra dei canali*
7. *Monitor*: frame trasmessi e ricevuti su tutti i canali radio
8. *Barra di stato*: stato della connessione selezionata

La suddivisione tra console, area di input e monitor si può modificare con il mouse.

## Console {#console}

Ogni canale ha una propria console.

| Colore | Significato |
|---|---|
| Blu | testo ricevuto |
| Rosso | testo inviato |
| Nero | messaggi di stato come «Connesso a DB0XYZ» |

Un punto verde al margine segna l’inizio di una connessione. `Ctrl` e `+` o `-` cambiano la dimensione del font, `Ctrl` e `0` la
ripristinano.

## Area di input {#input}

`Invio` invia la riga in cui si trova il cursore. Le righe inviate restano e si possono inviare di nuovo con `Invio`. `Ctrl` e `Invio`
inserisce una riga senza inviarla.

## Barra dei canali {#channels}

Ogni canale ospita una connessione. Si passa da uno all’altro con il mouse o con i tasti da `F1` a `F10`. L’icona mostra lo stato:

- foglio grigio: libero,
- foglio bianco: connesso, nessun testo non letto,
- foglio giallo: testo non letto.

Il numero dei canali si imposta in **Strumenti › Impostazioni › Generale**.

## Monitor {#monitor}

Il monitor mostra in rosso i frame trasmessi, in blu quelli ricevuti e in verde il loro contenuto:

```
[000: DB0XYZ > DL1ABC I23+]
```

Qui `DB0XYZ` trasmette a `DL1ABC`, sul primo canale radio, un frame I con N(R) = 2, N(S) = 3 e poll bit impostato. La notazione completa è in
[Monitor](page:monitor#line).

`F12` o **Monitor** nella barra dei canali lo mostra a grandezza piena, insieme alle stazioni ascoltate.

## Barra di stato {#status}

Da sinistra a destra:

| Campo | Significato |
|---|---|
| **Connesso** | stato del canale, altrimenti **Disconnesso**, **Connessione...** o **Disconnessione...** |
| vuoto | trasferimento o registrazione in corso |
| `DL1ABC` | nominativo proprio su questo canale |
| `DB0XYZ` | stazione remota |
| **Nodo** | tipo di stazione riconosciuto |
| `T0` | tentativi consecutivi senza risposta (tries) |
| `U0` | frame non ancora confermati |
| `F3` | T1 (FRACK) in secondi |
| `M7` | Maxframe |
| vuoto | stati come `busy`, `rbusy`, `reject` o `polling` |

Se `T` cresce mentre `U` non diminuisce, mancano le conferme della stazione remota. L’andamento nel tempo è mostrato dall’[ispettore del
collegamento](page:ax25#inspector).

## Computer e dispositivi {#computer}

Il nome a destra nella barra dei menu è il computer su cui lavora Paxon; «locale» indica il proprio. L’icona dell’antenna ha un punto verde
quando tutti i dispositivi sono pronti, altrimenti rosso. Un clic apre l’elenco dei dispositivi.

::: more
Comandare Paxon da un altro computer: [Suddivisione su due computer](page:remote-overview).
:::
