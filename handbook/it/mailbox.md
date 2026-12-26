Paxon riconosce gli elenchi dei messaggi dei sistemi BBS più diffusi. Nell’elenco i messaggi si possono segnare per leggerli o eliminarli; i
comandi corrispondenti li invia Paxon.

## Richiedere un elenco {#list}

I comandi per elencare e leggere dipendono dal software della BBS:

| BBS | Elenco | Lettura |
|---|---|---|
| DieBox, OpenBCM, BayBox | `list paxon` | `read paxon 12` |
| FBB, BPQMail | `l` | `r 1234` |

## Segnare i messaggi {#mark}

Le righe d’elenco riconosciute hanno un punto al margine. Un clic segna il messaggio da leggere, un altro toglie il segno.

![Un elenco nella BBS: due messaggi segnati da leggere, uno da eliminare](scene:mailbox-list)

Con la tastiera:

1. `F11` porta il cursore sull’ultima riga dell’elenco più recente.
2. `R` o la barra spaziatrice segna da leggere, `E` da eliminare; lo stesso tasto toglie il segno.
3. `Invio` invia i comandi per tutti i messaggi segnati.
4. `F11` torna alla fine.

`Ctrl` e `Freccia su` o `Freccia giù` passa all’elenco precedente o successivo. Il menu contestuale contiene le stesse funzioni:
**Segna messaggio da leggere**, **Segna messaggio da eliminare** e **Invia comandi**.

Se un messaggio si può eliminare lo decide la BBS, di norma solo per i messaggi propri.

## Salvare i messaggi {#save}

1. Avvia la registrazione con **File › Salva**.
2. Richiedi il messaggio.
3. Termina la registrazione con **Salva**.

I file contenuti nei messaggi, per esempio parti 7Plus, vengono riconosciuti da Paxon, vedi [Ricezione di file](page:receive-files) e
[7Plus](page:seven-plus).

## Scrivere messaggi {#write}

Il comando usuale è `s` con destinatario o rubrica, poi la BBS chiede il titolo. Il testo si può preparare nell’area di input con `Ctrl` e
`Invio`, oppure inviare con la [finestra di invio](page:send-files#text), compresi comando e fine messaggio.

## Accesso con password {#login}

Paxon risponde alle richieste di password secondo BayCom, MD5 e DieBox, vedi [Password](page:passwords).

::: tip
Se al margine non compaiono punti, Paxon non conosce il formato dell’elenco. Per aggiungerlo basta una segnalazione con il link in fondo a
questa pagina, con alcune righe dell’elenco e il nome del software della BBS.
:::
