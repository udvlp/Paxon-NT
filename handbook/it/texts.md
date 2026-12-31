In **Strumenti › Impostazioni › Testi** ci sono i testi che Paxon invia automaticamente, su comando remoto o alla pressione di un tasto.

## Panoramica {#which}

| Testo | Inviato |
|---|---|
| **Benvenuto** | dopo una connessione in entrata |
| **Benvenuto (assente)** | al suo posto, finché a Paxon non sono collegati né una finestra né Paxon Remote; vuoto: **Benvenuto** |
| **Commiato (//Q)** | a `//quit` |
| **Info sulla stazione (//I)** | a `//info`: di solito posizione, apparato e antenna |
| **Novità (//NE)** | a `//news` |
| da «Macro di testo 1» a «Macro di testo 10» | alla [pressione di un tasto](page:reading-writing#macros) |

Gli altri testi, se vuoti, non vengono inviati; a `//info` e `//news` segue allora un avviso corrispondente.

Il campo di immissione manda a capo le righe lunghe solo sullo schermo. I fine riga e le righe vuote vengono inviati come sono stati inseriti
con il tasto Invio.

## Segnaposto {#placeholders}

`%n` sta per il nome della stazione remota preso dal [database delle stazioni](page:stations) o, in mancanza, per il suo nominativo, `%%` per
un segno di percentuale.

## Testi per stazione {#per-station}

1. Scegli in **Strumenti › Stazioni** la stazione e la pagina **Testi**.
2. Scegli il testo e inserisci la versione specifica.
3. **Invia prima il testo predefinito** determina se il testo generale precede o viene sostituito.

## Lettere accentate e lunghezza {#style}

Salvo altra impostazione, i testi escono in Windows-1252. I terminali con un altro set di caratteri mostrano le lettere accentate in modo
errato; per loro la scelta sicura sono le lettere senza accento.

Una schermata di 2000 caratteri occupa il canale a 1200 bit/s per circa 15 secondi, senza contare conferme e ripetizioni. Tieni quindi brevi
i testi inviati automaticamente.
