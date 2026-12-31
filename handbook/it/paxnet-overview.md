PaxNet è il nodo di Paxon. Collega più canali radio e collegamenti IP: le stazioni lo connettono, indicano al prompt la loro destinazione e
vengono instradate fin lì. Con i nodi vicini scambia destinazioni tramite FlexNet e NET/ROM.

Per l’uso come terminale PaxNet non è necessario. È disattivato finché non lo configuri.

![Utenti, vicini e il proprio terminale su PaxNet](drawing:paxnet)

## Funzioni {#functions}

| Ambito | Funzioni |
|---|---|
| Utenti | prompt con i comandi di FlexNet, connect su tutti i canali, ricerca di stazioni, convers |
| Transito | connect attraverso il nodo, una connessione propria per ogni tratta; i frame UI vengono ripetuti |
| FlexNet | misura della latenza, destinazioni, ricerca del percorso, compressione dell’header, i vicini si trovano da sé |
| NET/ROM | `NODES`, circuiti, INP3 |
| Canale radio | master DAMA, più canali su un solo trasmettitore |
| Esercizio | beacon, lista di blocco, manutenzione da parte del sysop via radio, breve riavvio senza perdita delle connessioni |

Non è incluso un router IP. Una BBS esistente si può [collegare](page:paxnet-local).

::: since 4.0.4069
PaxNet ha anche una [BBS propria](page:paxnet-mailbox) per i messaggi al nodo, senza store and forward.
:::

## Canali {#channels}

PaxNet lavora su tutti i dispositivi per i quali Paxon gestisce da sé il layer 2: AXUDP, AXIP, IPKISS, 6PACK, KISS seriale e su TCP, SRP,
modem AATiS, TNC7multi, PR430, AGWPE e soundmodem. I TNC in hostmode e `PC/FlexNet` gestiscono il layer 2 nel dispositivo e non sono adatti
ai link con i vicini.

::: since 4.0.4066
Come [accesso](page:paxnet-ports#access) per gli utenti PaxNet usa anche i TNC in hostmode e `PC/FlexNet`.
:::

## Stazioni remote provate {#tested}

| Software | Provato |
|---|---|
| (X)NET 1.39 | FlexNet, NET/ROM, INP3, convers, come slave del master DAMA |
| LinBPQ 6.0.26 | NET/ROM, INP3; FlexNet con l’estensione FlexNet |
| FlexNet32 3.3g | FlexNet via AXUDP |
| conversd-saupp 1.70a | convers via TCP |

## Modalità {#mode}

Il nodo gira nel core, uno per core. Con PaxNet attivato il core continua dopo l’ultima finestra, fino all’uscita dalla sessione. Per il
funzionamento continuo è adatto il [servizio](page:without-window#system-service), anche su un
[computer senza desktop](page:paxnet-headless).

## Autorizzazione {#licence}

Un nodo via radio è una stazione a funzionamento automatico. A seconda del paese sono necessari un nominativo proprio o un’assegnazione
particolare, in Germania da parte della Bundesnetzagentur. Chiariscilo prima che PaxNet trasmetta su un canale radio. Per conoscerlo basta un
collegamento AXUDP.

## Pagine di questa parte {#pages}

| Compito | Pagina |
|---|---|
| Mettere in funzione un nodo | [Configurare PaxNet](page:paxnet-setup) |
| Usare un nodo | [Comandi al prompt](page:paxnet-visitor), [Convers](page:convers) |
| Collegarlo con altri nodi | [Vicini](page:paxnet-neighbours), [Partner del convers](page:convers-partners) |
| Adattare i canali radio | [Canali e numeri di porta](page:paxnet-ports) |
| Gestire una BBS | [BBS integrata](page:paxnet-mailbox) |
| Collegare una BBS | [BBS al nodo](page:paxnet-local) |
| Manutenzione via radio | [Sysop](page:paxnet-sysop) |
| Sorvegliare, bloccare, inviare beacon | [Esercizio](page:paxnet-operation) |
