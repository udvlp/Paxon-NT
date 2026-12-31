::: since 4.0.4069
PaxNet ha una propria BBS. È locale: i messaggi restano al nodo, non c’è store and forward. Si usa come DieBox, i suoi testi sono in inglese.
Un’altra BBS si può comunque [collegare](page:paxnet-local), anche in aggiunta.
:::

## Accesso {#enter}

`MAILBOX` al prompt del nodo porta nella BBS, in breve `M` o `MAIL`, e così `BBS`. Se ha un SSID proprio, basta un connect a quello, al prompt `C -7`.

```
=>mail

DB0XYZ Mailbox  Logins: 12
Hello Tom, last login 28.12.26 19:40
1 new message for you, 1 on boards

() DL1ABC de DB0XYZ>c

    #  Call   File    Nr. Date     @MBX   Bytes #LT Title
    1  DL2XYZ > ALL.....1 30.12.26 DB0XYZ  1204 090 Nuova antenna
    2  DL2XYZ > DL1ABC..4 30.12.26 DB0XYZ   412 180 Incontro venerdì

() DL1ABC de DB0XYZ>r dl1abc 4
```

Se c’è posta in attesa, il nodo lo segnala al connect e, finché sei al prompt, a ogni nuovo messaggio:
`*** 1 new message for you, MAIL shows it`

- Basta la prima lettera di un comando; `;` separa più comandi in una riga.
- Una riga vuota interrompe un output lungo.
- Paxon riconosce gli elenchi: i messaggi vi si possono [contrassegnare](page:mailbox#mark).

## Leggere {#read}

| Comando | Effetto |
|---|---|
| `CHECK` | le novità dall’ultimo `QUIT`, la più recente per prima |
| `C 10`, `C 2-`, `C 3-7` | contato dal messaggio più recente, al massimo 50 righe |
| `C < antenna` | con questo testo in mittente, rubrica o titolo |
| `LIST` | messaggi per te o della rubrica attuale |
| `L ALL 20-` | rubrica ALL dal numero 20 |
| `L ALL < testo` | con questo testo in mittente o titolo; `L ALL + < testo` cerca nei messaggi stessi |
| `READ` | tutti i messaggi per te o della rubrica attuale |
| `R ALL 12` | numero 12 della rubrica ALL; seguito da `+` con tutti i dati, da `&2000` a partire dal byte 2000 |
| `DIR` | rubriche con la durata in giorni; `DIR ALL` mostra il numero di messaggi, `DIR INFO` le descrizioni |

`LIST`, `READ` ed `ERASE` rendono attuale la rubrica indicata; compare allora tra parentesi nel prompt, e basta `R 3-5`. Gli intervalli sono
`7`, `3-9`, `20-` e `-5`.

## Scrivere {#send}

| Comando | Effetto |
|---|---|
| `S DL1ABC Incontro venerdì` | `SEND`: messaggio personale a DL1ABC |
| `S ALL Nuova antenna` | messaggio a tutti nella rubrica ALL |
| `S ALL #7 Field day` | lo stesso, per 7 giorni al massimo |
| `REPLY` | risposta al mittente dell’ultimo messaggio letto; `REP ALL 12` risponde a questo |
| `ERASE` | cancella tutti i messaggi per te o i tuoi nella rubrica attuale; `E ALL 12` solo questo |
| `UNERASE` | recupera ciò che hai cancellato dall’ultima pulizia |
| `T ALL 12 > VENDO` | `TRANSFER`: sposta un tuo messaggio in un’altra rubrica o a un nominativo |

Senza titolo la BBS lo chiede. Il testo termina con Ctrl+Z o con una riga che contiene solo `***END`. È salvato solo quando la BBS lo
comunica: `Message stored: DL1ABC 4, 412 bytes.` Se la connessione cade prima, il messaggio è perso.

Al posto del testo la BBS accetta un file con AutoBIN e lo restituisce allo stesso modo alla lettura, vedi
[Inviare file](page:send-files). `7Plus` passa come testo normale.

::: warning
Nella BBS solo mittente, destinatario e sysop vedono un messaggio personale. Via radio passa in chiaro, e nessuno verifica i nominativi: nulla
di riservato va messo lì.
:::

## Altri comandi {#others}

| Comando | Effetto |
|---|---|
| `NAME Tom` | nome per il saluto |
| `USERS` | stazioni nella BBS; `U DL2XYZ` mostra l’ultimo accesso |
| `MSG DL2XYZ Ciao` | una riga a una stazione che si trova nella BBS o al prompt del nodo |
| `INFO` | testo dell’operatore |
| `HELP` | elenco dei comandi; `H READ` ne spiega uno |
| `QUIT` | esce dalla BBS; tutto vale come visto |
| `BYE` | esce anch’esso, ma ciò che è nuovo resta nuovo |

Dopo un connect all’SSID della BBS, `QUIT` e `BYE` disconnettono; altrimenti riportano al prompt del nodo.

::: since 4.0.4070
| Comando | Effetto |
|---|---|
| `USERS *` | tutte le connessioni del nodo, come `USERS` al suo prompt |
| `VERSION` | versione del nodo |
| `CONVERS 7` | esce dalla BBS come `QUIT` e passa al [convers](page:convers), qui sul canale 7 |
| `WIDTH 60` | colonne del tuo schermo: le liste vengono accorciate a esse |
| `CHARSET utf8` | set di caratteri del tuo schermo, per le righe di `MSG`; i messaggi restano come sono stati scritti |

Queste parole valgono solo scritte per intero, così come `EXIT` come `QUIT`, `TALK` come `MSG` e `WHO` come `USERS`; una `/` davanti non
disturba. `WIDTH` e `CHARSET` valgono per [tutto il nodo](page:paxnet-visitor#others). Il numero può seguire direttamente la lettera:
`R12`, `L5-9`, `E3`.

La BBS risponde nella forma del [prompt](page:paxnet-visitor#prompt). `HELP` e la risposta a una riga vuota mostrano quali lettere di un
comando bastano.
:::

## Configurare {#setup}

1. Scegli **Strumenti › PaxNet** e la pagina **BBS**.
2. Spunta **Attiva la BBS**.
3. Inserisci le rubriche.
4. Fai clic su **OK**.

![La pagina «BBS» con tre rubriche](scene:mailbox-settings)

Ogni riga è una rubrica, `nome [giorni] [S] descrizione`:

| Riga | Effetto |
|---|---|
| `ALL 90 Tutto per tutti` | i messaggi restano 90 giorni, che è anche il valore predefinito |
| `SYSOP 0 S Dal sysop` | restano senza limite, e vi scrive solo il sysop |

Il nome ha al massimo 8 lettere, cifre, `-` e `_` e non può essere un nominativo. Gli utenti non creano rubriche.

| Impostazione | Significato |
|---|---|
| **SSID proprio** | SSID dell’intervallo di PaxNet che porta direttamente nella BBS; il primo resta al nodo. Una stazione con `LOCAL` sotto lo stesso SSID ha la precedenza |
| **Tieni i letti**, **Tieni i non letti** | giorni in cui restano i messaggi personali, 0 = senza limite |
| **Dimensione messaggio** | in kB, da 1 a 1000 |
| **Messaggi per stazione e giorno** | quanto una stazione può scrivere in 24 ore, 0 = senza limite |
| **Dimensione totale** | in MB; una volta raggiunta, la BBS non accetta più nulla |

PaxNet elimina ogni giorno dopo le 4 ciò che è scaduto o cancellato. Il numero di messaggi è indicato nello
[stato di PaxNet](page:paxnet-operation#status). Un [beacon](page:beacon-aprs#variables) con la variabile `%M` nomina le stazioni che hanno
posta.

## Sysop {#sysop}

Chi ha effettuato l’accesso al nodo come [sysop](page:paxnet-sysop) lo è anche nella BBS; `SYSOP` vale anche lì. Il sysop legge e cancella
tutto.

| Comando | Effetto |
|---|---|
| `D USER` | utenti della BBS |
| `SETL ALL 3-5 #30` | `SETLIFETIME`: questi messaggi restano 30 giorni, con `#0` senza limite |
| `KILL DL1ABC` | elimina una stazione con tutti i messaggi da essa e per essa |

Le rubriche si modificano al prompt del nodo con `READ R` e `WRITE R`.

## Risoluzione dei problemi {#trouble}

`*** no such board`
:   La rubrica non esiste. `DIR` mostra quelle presenti.

`*** a local mailbox: nothing goes on to`
:   Dietro il destinatario c’è `@` con un’altra BBS. Lì non viene inoltrato nulla, e nulla è stato salvato.

`*** the mailbox is full`
:   **Dimensione totale** è raggiunta.

Il connect all’SSID della BBS porta al prompt
:   La BBS è disattivata, o in **SSID proprio** ne figura un altro.
