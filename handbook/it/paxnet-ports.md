La pagina **Canali** in **Strumenti › PaxNet** stabilisce dove lavora il nodo e che cosa è consentito su ogni canale.

![I canali di PaxNet con numeri di porta e proprietà](scene:paxnet-channels)

## Numeri di porta {#numbers}

Gli utenti, il sysop e le righe delle impostazioni indicano un canale con il suo numero, da 0 a 99. Per impostazione predefinita è la posizione
nell’elenco dei dispositivi, contata da 0. Se cambi un **Numero di porta** nella finestra di dialogo, Paxon adegua le righe di vicini, vie di
ricerca e lista di blocco.

Per i canali degli utenti sono consueti numeri bassi. Compaiono in `PARMS` e vanno indicati nel testo per `INFO`. Lo stesso numero è mostrato
dal [monitor](page:monitor#line).

::: since 4.0.4067
Anche un numero dopo il nodo nel percorso di un frame UI indica il canale: con il percorso `DB0XYZ 2` il frame esce sulla porta 2. PaxNet
toglie il numero dal percorso.
:::

## Proprietà {#properties}

La casella nell’elenco attiva PaxNet sul canale. Per il canale selezionato vale:

| Impostazione | Effetto |
|---|---|
| **Gli utenti possono connettersi** | disattivata: solo vicini e ciò che arriva tramite loro; per tratte di link |
| **Riservato a PaxNet, non a Paxon** | il terminale lì non accetta connect e non propone il canale per le connessioni |
| **Trova da sé i vicini FlexNet** | vedi [FlexNet](page:paxnet-neighbours#flexnet) |
| **NET/ROM: invia e accetta NODES** | vedi [NET/ROM](page:paxnet-neighbours#netrom) |
| **Master DAMA** | PaxNet interroga (poll) gli utenti del canale |

Senza **Riservato a PaxNet, non a Paxon** terminale e nodo condividono il canale; i nominativi decidono chi riceve un connect.

## TNC in hostmode e PC/FlexNet {#access}

::: since 4.0.4066
Sui canali di questi dispositivi PaxNet offre solo l’accesso: le stazioni vi si connettono al nodo e dal prompt si raggiungono le stazioni sul
canale. I canali compaiono nell’elenco appena il dispositivo è in funzione, sono disattivati e hanno la proprietà **solo accesso**.

| | Su questi canali |
|---|---|
| possibile | connect al prompt, a destinazioni e vicini su altri canali, a stazioni sul canale, stazioni ascoltate, beacon |
| non possibile | vicini, digipeating, `FIND`, `PING`, master DAMA |

- Ogni nominativo di PaxNet occupa un canale del TNC in hostmode, dopo quelli di Paxon. Non impostare più SSID dei canali liberi del TNC.
- Verso l’esterno PaxNet chiama con il nominativo dell’utente e l’SSID invertito: `DL1ABC-1` diventa `DL1ABC-14`.
- Le connessioni su questi canali terminano al riavvio del core.
- `PC/FlexNet` e PaxNet hanno bisogno di nominativi diversi.
- Se il TNC supporta [6PACK](page:sixpack) o [KISS](page:kiss), configuralo piuttosto così: allora questi limiti non valgono.

La funzione non è ancora stata provata con un TNC o con `PC/FlexNet`.
:::

## Accesso via Internet {#internet}

Gli utenti da qualsiasi indirizzo raggiungono PaxNet tramite il dispositivo [AXUDP accesso utenti](page:axudp-users) senza esservi inseriti.
Su questo canale i nominativi non vengono verificati. Non usarlo quindi per i link: i vicini ricevono un proprio dispositivo
[AXUDP](page:axudp).

## Accesso con password all’accesso utenti AXUDP {#login}

::: since 4.0.4074
Nelle proprietà del dispositivo [AXUDP accesso utenti](page:axudp-users), pagina **Accesso**, puoi richiedere che le stazioni accedano prima
a [PaxNet](page:paxnet-overview). Fino ad allora l’accesso utenti accetta da una stazione solo connessioni a PaxNet stesso, e lì essa ha
solo il prompt: nessuna connessione oltre, nessun digipeating, niente convers, niente BBS.

1. Metti in servizio la porta in PaxNet, vedi [Proprietà](page:paxnet-ports#properties).
2. Attiva **Le stazioni accedono a PaxNet con LOGIN**.
3. In **Abilitati** inserisci in ogni riga un nominativo senza SSID e dopo la sua password, di almeno 20 caratteri. Vale per tutti gli SSID.
4. Comunica a ogni utente la sua password per una via riservata, non via radio né tramite l’accesso utenti.

L’utente si connette a PaxNet, immette [`LOGIN`](page:paxnet-visitor#others) e risponde alla richiesta di cinque posizioni della sua password.

- L’accesso vale per tutti gli SSID del nominativo a quell’indirizzo, anche dopo la disconnessione e per altre connessioni. Termina con un
  altro indirizzo, dopo un’ora senza segni di vita e quando togli il nominativo. Un keepalive lo mantiene.
- Dopo tre risposte sbagliate il nominativo è bloccato per 60 minuti.
- Alle stazioni che non hanno effettuato l’accesso viene inviato solo ciò che è per loro, nessun beacon.
- Anche il sysop accede qui prima con `LOGIN` e poi con `SYSOP`.
- I nodi vicini non possono accedere. Hanno bisogno di un dispositivo [AXUDP](page:axudp) con indirizzo fisso.

AXUDP resta non cifrato: ogni accesso rivela cinque caratteri della password, e chi falsifica l’indirizzo di un utente che ha effettuato
l’accesso può trasmettere a suo nome. Usa password lunghe e casuali e cambiale di tanto in tanto.
:::

## DAMA {#dama}

Come master DAMA PaxNet interroga a turno le stazioni connesse, che trasmettono solo su richiesta. Ciò evita collisioni sui canali in cui gli
utenti non si ascoltano tra loro.

- Le stazioni con dati vengono interrogate più spesso, quelle inattive solo ogni 10 secondi.
- Ogni 30 secondi il master lascia una pausa per nuovi connect.
- Su un canale può operare un solo master. Sulle tratte di link DAMA resta disattivato.

L’utente non deve attivare DAMA in Paxon; il suo terminale riconosce il master dai frame di questo.

::: more
La funzione è stata provata con (X)NET come slave, non ancora con un TNC su un canale radio.
:::

## Più canali su un trasmettitore {#shared}

I canali che condividono un trasmettitore o un’antenna non devono trasmettere contemporaneamente. In
**Canali su un solo trasmettitore, per riga** si inserisce per ogni trasmettitore una riga con i numeri di porta e il baud rate via radio:

```
1 2 9600
```

I canali trasmettono allora a turno. Paxon calcola il tempo di trasmissione da lunghezza e baud rate; senza indicazione valgono 1200 bit/s. I
soundmodem sulla stessa radio si coordinano già da sé.

## Parametri di trasmissione {#tx}

TX delay, persistence e slot time appartengono al dispositivo e si trovano in **Strumenti › Impostazioni › Dispositivi**. Il sysop può
modificare il TX delay anche [via radio](page:paxnet-sysop#commands).
