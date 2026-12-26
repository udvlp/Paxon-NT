Funzioni della console e dell’area di input, registrazione, macro di testo e set di caratteri.

## Invio {#input}

`Invio` invia la riga in cui si trova il cursore. Le righe inviate restano nell’area di input e si possono inviare di nuovo.

- `Ctrl` e `Invio`: nuova riga, senza inviare.
- `Ctrl`, `Maiusc` e `Invio`: invia la riga senza CR finale.
- `^` e una lettera: carattere di controllo, per esempio `^Z` (0x1A) come fine messaggio in molte BBS.

Le righe incollate dagli appunti vengono inviate solo con `Invio`.

## Scorrimento {#scroll}

La rotella del mouse, la barra di scorrimento e `PagSu` scorrono nella console. Il testo nuovo non sposta la vista. `F11` salta alla fine e
nell’area di input; `Tab` e `Maiusc` e `Tab` passano da un’area all’altra.

![Console, area di input e monitor](scene:main-connected)

## Ricerca e copia {#find}

**Modifica › Trova** (`Ctrl` e `F`) cerca nell’area attiva, `Ctrl` e `G` salta all’occorrenza successiva. Il testo selezionato si copia con
`Ctrl` e `C`. **Modifica › Svuota finestra di output** svuota la console del canale dopo una richiesta di conferma.

## Registrazione in un file {#save}

**File › Salva** scrive da quel momento tutto il testo del canale in un file, finché non si sceglie di nuovo **Salva**. La barra di stato
mostra il nome del file. Il testo si può accodare a un file esistente.

Se è selezionato del testo, il comando salva solo la selezione.

## Macro di testo {#macros}

Dieci testi si possono assegnare a tasti, in **Strumenti › Impostazioni › Testi** a partire da «Macro di testo 1 (Ctrl+1)».

1. `Ctrl` e un tasto da `1` a `9` invia subito la macro.
2. `Ctrl`, `Maiusc` e un tasto da `1` a `0` la inserisce nell’area di input.

La decima macro è disponibile solo nel secondo modo, perché `Ctrl` e `0` ripristina la dimensione del font.

## Eco locale {#echo}

Paxon mostra da sé il testo inviato. Se la stazione remota trasmette un’eco, disattiva **Connessione › Eco locale** per questo canale.

## Orario {#timestamp}

**Orario** in **Strumenti › Impostazioni › Generale** antepone al testo l’ora di ricezione. Indipendentemente da ciò la mostra il tooltip al
margine sinistro della riga.

## Set di caratteri {#charset}

In ricezione Paxon riconosce da sé la codifica. Per l’invio vale **Connessione › Set di caratteri**, per ogni connessione:

| Scelta | Uso |
|---|---|
| **Latin-1** | predefinito; BBS e terminali meno recenti (Windows-1252) |
| **UTF-8** | software attuale |
| **Automatico** | UTF-8, appena la stazione remota lo usa |

## Dimensione del font {#zoom}

`Ctrl` e `+` o `-` cambia la dimensione del font in console, area di input e monitor, `Ctrl` e `0` la ripristina. Font e colori sono in
[Aspetto e suoni](page:look-sound).
