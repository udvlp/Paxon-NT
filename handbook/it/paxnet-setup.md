Questa pagina configura un nodo con un canale per gli utenti. Vicini e altre funzioni seguono nelle pagine successive.

## Requisiti {#needs}

- Almeno un [dispositivo adatto](page:paxnet-overview#channels), configurato e pronto all’uso.
- Un nominativo per il nodo. I nominativi con SSID inseriti come propri in **Strumenti › Impostazioni** restano al terminale; PaxNet non li
  accetta.

## Attivazione {#switch-on}

1. Scegli **Strumenti › PaxNet**.
2. Inserisci in **Nominativo (senza SSID)** il nominativo, per esempio `DB0XYZ`.
3. Stabilisci con **SSID da** e **a** l’intervallo a cui il nodo risponde. Con il primo SSID si identifica.
4. Metti il segno di spunta su **Attiva PaxNet**.
5. Controlla in **Canali** su quali canali lavora PaxNet e se lì è attivata l’opzione **Gli utenti possono connettersi**.
6. Fai clic su **OK**.

![PaxNet con nominativo, intervallo di SSID e password sysop](scene:paxnet)

La finestra di dialogo mostra lo stato «Pronto - DB0XYZ» non appena il nodo è in funzione.

::: tip
Prevedi un intervallo di SSID ampio. Il [convers](page:convers-partners#call) occupa verso i vicini diretti un secondo SSID, una
[BBS](page:paxnet-local) può riceverne un altro. FlexNet annuncia l’intero intervallo come un’unica destinazione.
:::

## Prova {#test}

PaxNet compare nella finestra di dialogo **Connetti** come canale proprio «PaxNet».

1. Scegli **Connessione › Connetti**, come canale «PaxNet» e come stazione il nominativo del nodo.
2. Al prompt `=>`, `PARMS` mostra le porte con i loro contatori, `HELP` i comandi.
3. Controlla il connect dall’esterno, via radio o da una seconda stazione.

Su questo canale sei [sysop](page:paxnet-sysop#local) senza password. Esso conduce anche attraverso il nodo: come stazione si può indicare
qualsiasi destinazione che PaxNet conosce.

## Saluto e testi {#texts}

La pagina **Testi** contiene:

| Campo | Uso |
|---|---|
| **Benvenuto** | segue «PaxNet» e la versione nella prima riga |
| **Risposta a INFO** | posizione, frequenze, gestore |
| **Risposta ad AKTUELL** | novità |
| **Risposta a HELP** | vuoto: elenco dei comandi |

Il saluto dovrebbe essere breve; viene inviato a ogni connect.

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **SSID da**, **a** | SSID del nodo, da 0 a 15 |
| **Disconnetti dopo** | minuti senza traffico fino alla disconnessione di un utente, predefinito 30, 0 = mai |
| **Connessioni per stazione** | connessioni contemporanee di una stazione, predefinito 16, 0 = illimitate |
| **Password sysop** | almeno 20 caratteri, vedi [Sysop](page:paxnet-sysop#password) |

## Risoluzione dei problemi {#trouble}

«Nessun nominativo proprio indicato per PaxNet»
:   Il campo **Nominativo (senza SSID)** è vuoto o non contiene un nominativo valido.

Le stazioni non ricevono risposta al connect
:   Il nodo risponde solo agli SSID dell’intervallo. Controlla inoltre lo stato del dispositivo e il [monitor](page:monitor).

Le stazioni ricevono un `DM`
:   Sul canale manca **Gli utenti possono connettersi**, la stazione è nella [lista di blocco](page:paxnet-operation#blocked), oppure ha
    raggiunto il numero di connessioni consentito.

Al posto del prompt risponde il terminale
:   Il nominativo con questo SSID si trova anche tra i nominativi propri di Paxon.
