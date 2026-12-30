Il database delle stazioni contiene per ogni stazione remota nome, tipo e note, oltre alle impostazioni che per essa differiscono da quelle
generali.

![Il database delle stazioni con la voce DB0XYZ](scene:stations)

## Creare voci {#add}

1. Scegli **Strumenti › Stazioni** o **Stazioni** nella barra dei comandi.
2. Fai clic su **Aggiungi** e inserisci il nominativo.
3. Completa a destra i dati desiderati; valgono subito.

Una voce senza SSID vale per tutti gli SSID del nominativo, salvo quelli che hanno una voce propria.

::: since 4.0.4062
Se sul canale attivo c’è una connessione, all’apertura è selezionata la voce della stazione remota. Se non ne ha una, dopo **Aggiungi**
il suo nominativo è già nel campo di immissione.
:::

## Nome, tipo, note {#general}

**Nome**
:   Sostituisce `%n` nei [testi](page:texts#placeholders) e compare nel tooltip del nominativo nella console. La stazione remota può
    inserirlo da sé con `//name`.

**Tipo**
:   **Terminale**, **BBS**, **Nodo**, **Convers** o **Cluster**. Con **Automatico** Paxon lo ricava dalle prime righe. Dal tipo dipende se
    i [comandi remoti](page:remote-commands) vengono eseguiti e i file [ricevuti automaticamente](page:receive-files#automatic). Se il
    riconoscimento è sbagliato, impostalo qui.

**Note**
:   Testo libero, per esempio frequenza, gestore e comandi.

**Firewall**
:   Comportamento con le connessioni da questa stazione, vedi [Connessioni in entrata](page:incoming#per-station).

**Lingua**
:   Lingua in cui Paxon invia i suoi testi a questa stazione: benvenuto e commiato, finché non sono stati modificati, e risposte ai
    [comandi remoti](page:remote-commands). **Come Paxon** è la lingua del programma. I tuoi testi restano come sono.

::: since 4.0.4069
Un cambio di **Tipo** ha effetto immediato, anche su una connessione in corso con esattamente questo nominativo.
:::

## Impostazioni specifiche {#own}

Le altre pagine corrispondono a quelle delle impostazioni generali, ma valgono solo per questa stazione:

- **Password**: accessi a cui Paxon risponde, vedi [Password](page:passwords).
- **Testi**: benvenuto e commiato propri. Con **Invia prima il testo predefinito** viene inviato prima il testo generale.
- **Comandi remoti**: comandi permessi.
- **Suoni**: con **Suono proprio**, suoni diversi, per esempio quando la stazione si connette.

## Rimuovere voci {#remove}

**Rimuovi** elimina la stazione con tutti i suoi dati dopo una richiesta di conferma. Il database fa parte di ogni [backup](page:backup).
