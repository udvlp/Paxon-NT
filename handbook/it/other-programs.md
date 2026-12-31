Un TNC o una scheda audio si possono aprire da un solo programma alla volta. Paxon mette quindi i suoi canali radio a disposizione di altri
programmi tramite un server KISS e un server AGWPE, per esempio per una mappa APRS.

::: since 4.0.4071
Script e agenti IA hanno un’interfaccia propria, vedi [Script e agenti IA](page:scripts).
:::

## Attivazione {#switch-on}

1. Fai clic sul nome del computer a destra nella barra dei menu e scegli **Raggiungibile da altri computer**.
2. Attiva nella pagina **Server KISS** l’opzione **Attiva il server KISS**.
3. Fai clic su **Applica**. Sotto compare l’indirizzo del server.
4. Scegli nell’altro programma *KISS su TCP* (anche *TCPKISS* o *Network KISS*) con l’indirizzo `127.0.0.1` e la porta `8001`.

![La pagina «Server KISS» con un programma collegato](scene:kiss-server)

La pagina elenca i programmi collegati. I frame che trasmettono compaiono nel [monitor](page:monitor).

## KISS o AGWPE {#which}

| Pagina | Uso |
|---|---|
| **Server KISS** | programmi che usano un TNC KISS su TCP; il layer 2 è nel programma |
| **Server AGWPE** | programmi per l’AGW Packet Engine; in più connessioni tramite il layer 2 di Paxon e dati del monitor |

I due server possono funzionare contemporaneamente. Di solito si usano la porta 8001 per KISS e la 8000 per AGWPE. Per l’APRS sono adatti
entrambi.

::: since 4.0.4065
Se un programma trasmette via KISS con ACKMODE, Paxon conferma ogni frame appena è stato trasmesso.
:::

## Connessioni {#connections}

Tramite il server AGWPE un programma può stabilire connessioni e accettarle con il nominativo che ha registrato. Assegnagli un SSID che Paxon
non usa: le connessioni verso i nominativi propri di Paxon vanno sempre a Paxon. Se due programmi registrano lo stesso nominativo, lo ottiene
il primo.

Queste connessioni non occupano canali in Paxon. La pagina **Server AGWPE** le mostra accanto al rispettivo programma. Se il programma
termina, Paxon chiude le sue connessioni.

I programmi con un proprio layer 2 possono gestire connessioni anche tramite KISS, ma non attraverso TNC in hostmode e FlexNet.

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Solo programmi su questo computer** | accesso solo locale |
| **Anche programmi nella rete locale** | accesso da altri computer tramite l’indirizzo di questo computer |
| **Solo questi indirizzi** | limitazione a indirizzi o reti, separati da virgole, per esempio `192.168.1.0/24`; vuoto: tutti |
| **Canale** | un canale radio o **Tutti i canali**; in tal caso il programma sceglie con il numero di porta, l’elenco sotto mostra la corrispondenza |
| **I programmi ricevono anche ciò che trasmettono Paxon e gli altri** | senza segno di spunta ottengono solo i frame ricevuti via radio |

::: warning
KISS e AGWPE non hanno un’autenticazione efficace. Chi raggiunge la porta può trasmettere con le tue radio. Aprila solo in reti affidabili,
possibilmente solo per singoli indirizzi, e non inoltrarla da Internet.
:::

## Risoluzione dei problemi {#trouble}

«Non ancora in funzione»
:   La porta è occupata, spesso da Dire Wolf sulla 8001. Scegline un’altra, anche nel programma.

«Un dispositivo di Paxon si collega già alla porta 8001 di questo computer»
:   Dire Wolf è configurato come [dispositivo](page:devices) ed è lui stesso in ascolto su questa porta. Scegline un’altra per il server,
    per esempio 8002.

Il programma non riceve nulla
:   Controlla che la pagina lo mostri come collegato e confronta il numero di porta. Alcuni programmi contano da 0, altri da 1.

Il programma non trasmette
:   Il canale radio deve essere pronto in Paxon. Se il frame compare nel monitor, Paxon l’ha trasmesso.

Il programma non stabilisce connessioni
:   Le connessioni tramite il layer 2 di Paxon richiedono il **Server AGWPE**. Controlla il numero di porta e, nel monitor, se `SABM` viene
    trasmesso e riceve risposta.

Il programma non è raggiungibile
:   Deve registrare il suo nominativo, e questo non deve essere inserito in Paxon.

Attraverso un TNC in hostmode o FlexNet il programma riceve soltanto
:   Questi dispositivi accettano solo frame UI con testo, come nell’APRS, e connessioni tramite il **Server AGWPE**.

Manca un canale radio nell’elenco
:   I canali radio dei TNC in hostmode e di FlexNet compaiono solo quando il dispositivo è in funzione.
