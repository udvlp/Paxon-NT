::: since 4.0.4068
Un modem PACTOR di SCS porta Paxon in onde corte: PACTOR e packet sono due canali radio di un solo dispositivo. Paxon riconosce da sé il tipo
del modem e lo raggiunge via porta seriale, USB o rete.
:::

## Dispositivi adatti {#hardware}

| Dispositivo | Canali radio |
|---|---|
| DR-9400 | `DR-9400 Packet` e `DR-9400 PACTOR`; anche via rete |
| DR-7000, DR-7400, DR-7800 | una porta packet e una porta PACTOR |
| PTC-II, PTC-IIpro, PTC-IIe, PTC-IIex, PTC-IIusb | PACTOR e le porte packet dei modem integrati |

Le indicazioni si basano sulla documentazione del produttore; i modem DR non sono ancora stati provati con Paxon NT. Tracker e DSP TNC non hanno
il PACTOR; usali con [KISS](page:kiss) o in [hostmode](page:hostmode).

## Requisiti {#needs}

- modem con hostmode WA8DED nel firmware, come fornito da SCS,
- porta seriale, USB o, con il DR-9400, un collegamento di rete,
- il baud rate impostato nel modem.

## Configurazione {#setup}

![Le proprietà di un modem PACTOR](scene:pactor)

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `SCS PACTOR/PR`.
2. In **Porta** scegli la [porta seriale](page:devices#serial-ports) oppure inserisci l’indirizzo del DR-9400 con la porta 3000, per esempio
   `pxdragon-lan:3000`, via Wi-Fi `pxdragon-wlan:3000`.
3. Con un collegamento seriale scegli il **Baud rate**; il valore predefinito è 38400 baud.
4. Fai clic su **OK** e poi su **Applica**.

Quando il modem è **Pronto**, la finestra indica i suoi canali radio con il tipo riconosciuto. Un modem già configurato come `Hostmode` continua a
funzionare senza modifiche; anche passando a `SCS PACTOR/PR` gli identificatori dei suoi canali radio restano gli stessi.

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Modulazione (packet)** | `R300` e `R600` sono Robust Packet in onde corte, `1200` AFSK, `9600` FSK; **invariata** lascia l’impostazione del modem |
| **TXDELAY (packet, ms)** | ritardo dopo il passaggio in trasmissione, fino a 30000 ms; 0 lascia l’impostazione del modem |
| **Mostra le connessioni PACTOR di altre stazioni** | modalità Listen sul canale PACTOR |
| **Inizializzazione**, **Deinizializzazione** | altri comandi dell’hostmode, vedi [TNC in hostmode](page:hostmode#init) |

Paxon imposta modulazione e TXDELAY solo sui modem DR. Con il PTC-II i relativi comandi vanno nell’**Inizializzazione**. Anche lì il DR-9400 si
aspetta i tempi in millisecondi.

## Connessione {#connect}

Nella finestra **Connetti** scegli il canale radio per PACTOR o per packet. Durante una connessione PACTOR due comandi regolano la direzione di
trasmissione:

| Comando | Tasto | Effetto |
|---|---|---|
| **Connessione › Pactor › ChangeOver** | `Ctrl+Y` | cede la trasmissione appena tutto è stato inviato |
| **Connessione › Pactor › BreakIn** | `Ctrl+B` | prende la trasmissione dall’altra stazione |

## Risoluzione dei problemi {#trouble}

«Il TNC non risponde»
:   Controlla alimentazione, cavo e **Baud rate**, in rete indirizzo e porta. Nessun altro programma deve occupare il modem.

Un altro programma non riconosce più il modem DR
:   All’apertura Paxon disattiva la compatibilità PTC-II (`PTCC 0`), perché il modem indichi il suo tipo; programmi come AirMail ne hanno
    bisogno. Non viene salvato: spegni e riaccendi il modem, oppure inserisci `PTCC 1` in modalità terminale.

In PACTOR non si stabilisce alcuna connessione
:   Controlla frequenza, banda laterale e livello audio sul ricetrasmettitore; Paxon non li imposta.
