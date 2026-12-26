7Plus codifica i file binari come testo, in modo che si possano depositare e inoltrare come messaggi nelle BBS. Paxon contiene codificatore,
decodificatore e correzione errori; non serve un programma esterno.

## Ricezione {#receive}

Leggi i messaggi con le parti in un ordine qualsiasi, preferibilmente con i [segni nell’elenco](page:mailbox#mark). Le parti hanno le
estensioni `.p01`, `.p02` e così via, un file non diviso `.7pl`.

Paxon salva le parti nella cartella di ricezione e segnala quali mancano ancora. Con l’ultima decodifica il file, segnala «File 7Plus
decodificato» ed elimina le parti.

Entrambe le cose si possono disattivare in **Strumenti › Impostazioni › File**: **Unisci automaticamente le parti** ed
**Elimina poi le parti** (`decode_7plus` e `delete_7plus_parts` sotto `[files]` in `paxon.toml`).

## Correzione errori {#damaged}

Ogni riga ha un checksum. I singoli caratteri errati li corregge Paxon stesso. Se mancano righe o non sono correggibili, scrive un
*rapporto errori* (`.err`):

1. Invia il rapporto errori come messaggio al mittente del file.
2. Il mittente ne ricava un *file di correzione* (`.cor`) con le righe mancanti.
3. Leggi il file di correzione. Paxon completa le righe e decodifica il file.

Fino a quel momento le parti devono restare nella cartella di ricezione. Rapporto errori e file di correzione corrispondono a quelli di
7PLUS 2.25.

## Invio {#send}

1. Sul canale della BBS scegli **File › Invia** e il protocollo **7Plus**.
2. Scegli il file, al massimo 8 MB.
3. Inserisci nel passo successivo in **Testo prima** il comando di invio, per esempio `s pictures@dl %n (%p/%q)`, e in **Testo dopo** il fine
   messaggio `^Z`. Così ogni parte diventa un messaggio a sé. Entrambi sono anche tra i **Modelli**.
4. Fai clic su **Fine**.

La sintassi del comando di invio dipende dal software della BBS.

## Creare un file di correzione {#correction}

Se ricevi un rapporto errori per un file che hai inviato, Paxon crea il file di correzione e propone di inviarlo. Il file originale deve
trovarsi ancora nello stesso posto, invariato.

::: tip
In una connessione diretta tra due terminali è preferibile Didadit: trasferisce in binario, quindi con meno overhead, e può riprendere i
trasferimenti.
:::
