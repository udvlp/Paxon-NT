Un vicino è un altro nodo con cui PaxNet mantiene una connessione permanente e scambia destinazioni. Il link va inserito da entrambi i
gestori.

![Quattro nodi con FlexNet e NET/ROM, e che cosa ne conosce DB0XYZ](drawing:paxnet-net)

## Inserire i vicini {#add}

1. Configura il collegamento come dispositivo, per esempio [AXUDP](page:axudp).
2. In **Strumenti › PaxNet**, pagina **Canali**, leggi il numero di porta del canale.
3. Inserisci nella pagina **Vicini** una riga per ogni vicino.
4. Sulle tratte di solo link togli il segno di spunta da **Gli utenti possono connettersi**. Il vicino e tutto ciò che arriva tramite esso
   restano ammessi.

![Tre vicini: FlexNet, NET/ROM e una BBS](scene:paxnet-neighbours)

Struttura di una riga: `porta nominativo [digipeater] [tipo] [numero] [carattere]`

| Riga | Vicino |
|---|---|
| `2 DB0ABC` | FlexNet sulla porta 2 |
| `1 DB0ABC DB0DIG` | FlexNet sulla porta 1 tramite il digipeater DB0DIG |
| `3 DB0NET NETROM 192` | NET/ROM con qualità 192 |
| `3 DB0NET INP3` | NET/ROM con INP3 |
| `1 DB0MBX-8 LOCAL` | stazione senza protocollo di rete, vedi [BBS al nodo](page:paxnet-local) |

## FlexNet {#flexnet}

I costi sono latenze in 1/10 s. PaxNet misura di continuo ogni link e sceglie il percorso con la somma minore. Un carattere alla fine della riga
limita ciò che viene annunciato:

| Carattere | Effetto |
|---|---|
| `-` | il vicino stesso non viene annunciato agli altri |
| `!` | le destinazioni del vicino non vengono annunciate agli altri |
| `>` | entrambe le cose |
| `)` | entrambe le cose, e gli utenti non vedono il vicino |
| `+` | costo aumentato di 2000, solo via di riserva |
| `=` | le destinazioni del vicino non vengono annunciate agli altri, esso stesso non riceve destinazioni |
| `<` | il vicino non riceve destinazioni |

::: since 4.0.4070
Se un percorso cade o peggiora, PaxNet ne prende subito un altro quando il costo di questo mostra che non ripassa da PaxNet stesso.
Altrimenti ritira la destinazione e aspetta che i vicini lo sappiano: 30 s e due latenze del link più lento, al massimo 5 minuti finché i
costi annunciati continuano a salire. Per questo tempo la destinazione manca dall’elenco.

Un link che cade più di tre volte in un’ora costa 20 in più per ogni ulteriore caduta, finché questa non risale a un’ora prima. Se PaxNet
deve ripetere dei frame, il costo sale con la loro quota: se un frame su due parte due volte, la latenza propria conta una volta e mezza, al
massimo quattro volte. Se un link diventa all’improvviso più lento, il suo costo sale dopo tre misure.

Se una richiesta di connessione torna a PaxNet attraverso altri nodi o il link cade durante la connessione, PaxNet prova una volta per un
altro percorso. Se non ce n’è nessuno, chi chiama riceve subito un rifiuto. Se la stazione chiamata non risponde o rifiuta, non ci sono
altri tentativi.
:::

Con **Trova da sé i vicini FlexNet** nella pagina **Canali** i nodi di un canale comune si chiamano con frame UI a `FLXNET` e stabiliscono il
link senza alcuna riga inserita. È adatto a canali su cui operano solo nodi conosciuti.

::: since 4.0.4071
Una stazione trovata così vale come nodo solo dopo aver inviato l’init FlexNet sul link. Fino ad allora ha solo i diritti di un utente: se si
connette a PaxNet e invia testo, oppure nulla per 30 secondi, riceve il prompt.
:::

## NET/ROM {#netrom}

1. Assegna nella pagina **Rete** un **Alias** di al massimo sei caratteri. Senza alias NET/ROM è disattivato.
2. Inserisci il vicino con `NETROM` e la qualità oppure con `INP3`.
3. Attiva per il canale **NET/ROM: invia e accetta NODES** se lì devono circolare i broadcast. Con INP3 i vicini scambiano le loro
   destinazioni tramite il link.

PaxNet raggiunge i vicini NET/ROM e i nodi dietro di essi tramite circuiti, le destinazioni FlexNet tramite il layer 2.

## Altro lato {#other-side}

Negli esempi PaxNet è DB0XYZ all’indirizzo `paxnet.example.org`; entrambi i lati usano la porta UDP 10093.

### (X)NET {#xnet}

In `AUTOEXEC.NET`, porta 1:

```
att ip0 axudp 1 1 l10093 d10093 <IP di DB0XYZ>
router flexnet add 1 DB0XYZ
```

Per NET/ROM e INP3, al posto della seconda riga:

```
po 1 acon 1
po 1 quality 200
router bc add 1 DB0XYZ
```

(X)NET risponde sempre all’indirizzo e alla porta inseriti. Dietro NAT è quindi necessario un inoltro di porte dal lato di PaxNet.

### LinBPQ {#linbpq}

In `bpq32.cfg` per NET/ROM:

```
PORT
 PORTNUM=2
 ID=AXUDP
 DRIVER=BPQAXIP
 QUALITY=200
 CONFIG
 UDP 10093
 BROADCAST NODES
 MAP DB0XYZ paxnet.example.org UDP 10093 B
ENDPORT

ROUTES:
DB0XYZ,200,2
***
```

INP3 richiede `ENABLEINP3=1` nella porta, la rotta `DB0XYZ,200,2,0,0,0,1` e a livello globale `PREFERINP3ROUTES=1`. LinBPQ scarta i frame delle
stazioni senza voce `MAP`; le connessioni via NET/ROM non ne sono interessate.

### FlexNet32 {#flexnet32}

1. Aggiungi in FlexNet un canale con il driver AXIP. Inserisci indirizzo IPv4 e porta UDP di PaxNet e la porta propria; il valore predefinito
   è 93.
2. Inserisci DB0XYZ come link su questo canale.

FlexNet32 controlla indirizzo e porta del mittente. Dietro NAT il router deve lasciare invariata la porta.

### PaxNet {#paxnet}

Entrambi i lati inseriscono il dispositivo e la riga del vicino. Se la riga manca da un lato, lì il nodo compare al prompt come un normale
utente.

## Vie di ricerca per FIND {#find}

`FIND` chiama su tutti i canali su cui gli utenti possono connettersi. Le voci in **Vie di ricerca per FIND** sostituiscono questo valore
predefinito, per esempio `1` per la porta 1 diretta e `1 DB0DIG` tramite un digipeater.

La via di ricerca `14 DB0ABC` passa per un nodo vicino: questo inoltra la chiamata e trova così stazioni al suo accesso utenti. Con FlexNet
va aggiunto l’SSID della porta degli utenti, per esempio `14 DB0ABC-3`. Ogni accesso è una via di ricerca a sé; la
risposta indica quello a cui si trova la stazione.

::: since 4.0.4064
Il nodo nella via di ricerca non deve essere un vicino: PaxNet inserisce da sé i nodi intermedi, come con `CONNECT`, anche se la via passa
per un’altra porta. La porta indicata vale se PaxNet vi ascolta direttamente quel nodo o non conosce alcuna via verso di esso.
:::

PaxNet stesso inoltra su tutte le porte degli utenti la chiamata di ricerca di un altro nodo, se non conosce la stazione.

## Impostazioni di rete {#settings}

| Impostazione | Significato |
|---|---|
| **Alias** | nome in NET/ROM, vuoto: niente NET/ROM |
| **Invia NODES ogni** | intervallo dei broadcast in minuti, predefinito 60, 0 = mai |
| **Orizzonte** | le destinazioni FlexNet con questa latenza o più sono escluse, da 16 a 5000, predefinito 3000 |
| **Vie di ricerca per FIND** | porte e digipeater per `FIND` |

## Risoluzione dei problemi {#trouble}

Lo stato è mostrato da `LINKS` al prompt e da **Visualizza › Stato di PaxNet**, i frame dal [monitor](page:monitor).

Stato **connessione**
:   Il vicino non risponde. Controlla collegamento, numero di porta e nominativo, compreso l’SSID.

Stato **in attesa**
:   Il layer 2 è stabilito, il protocollo di rete non risponde: sull’altro lato manca la voce, oppure è configurato per l’altro protocollo.

Stato **connesso**, ma nessuna destinazione
:   Dopo la connessione il primo scambio con FlexNet dura fino ad alcuni minuti. Se l’elenco resta vuoto, un carattere nella riga dell’altro
    lato trattiene le destinazioni.

Costo 600 poco dopo la connessione
:   La latenza non è ancora stata misurata. Il valore scende con le misure successive. Dopo una caduta del link FlexNet mostra più a lungo
    ai suoi utenti costi più alti, perché la sua media comincia da 600; PaxNet ne tiene conto dalla versione 4.0.4070 e toglie questa parte.

«Riga non compresa»
:   L’ordine dei dati non è giusto, oppure manca il numero di porta.
