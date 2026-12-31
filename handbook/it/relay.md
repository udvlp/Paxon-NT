Un *relay* fa da tramite tra computer che non si raggiungono direttamente, per esempio dietro NAT, CGNAT o nella rete mobile. Computer radio e
portatile stabiliscono entrambi una connessione in uscita verso il relay; inoltro di porte, DynDNS e VPN non servono. Nella stessa rete basta
la [via diretta](page:lan).

![Computer radio e portatile si collegano al relay con connessioni in uscita](drawing:relay)

## Requisiti {#needs}

- Paxon è in funzione sul computer radio; vedi [Funzionamento senza finestra](page:without-window).
- Entrambe le reti ammettono HTTPS in uscita (porta TCP 443).
- Il core si collega al relay solo se attivi espressamente questa opzione.

## Configurare il computer radio {#radio-computer}

1. Fai clic sul nome del computer a destra nella barra dei menu e scegli **Raggiungibile da altri computer**.
2. Attiva nella pagina **Accesso** l’opzione **Anche via Internet (relay)** e fai clic su **Applica**.
3. Attendi che compaia «Connesso al relay» con l’*ID del relay*.
4. Fai clic su **Autorizza un computer**, assegna un nome e fai clic su **Autorizza**.
5. Trasferisci la riga di accesso sul portatile.

![La pagina «Accesso» con il relay attivato](scene:relay)

È preimpostato il relay pubblico `wss://relay.paxon.app`. Un altro indirizzo, per esempio quello di un [relay proprio](page:own-relay), si
inserisce dopo un clic su **Altro**.

::: tip
Attiva il relay prima di autorizzare il computer. La riga di accesso contiene allora relay e ID; in un accesso rilasciato prima mancano.
:::

## Configurare il portatile {#laptop}

1. Fai clic sul nome del computer a destra nella barra dei menu e scegli **Aggiungi un altro computer**.
2. Incolla la riga di accesso o scegli con **Immagine QR** un’immagine del codice.
3. Assegna un nome breve e fai clic su **OK**.

Se il portatile si trova a volte nella stessa rete, inserisci in **A mano** anche l’indirizzo locale. Paxon prova prima l’indirizzo, poi il
relay.

In un accesso rilasciato prima dell’attivazione, **Relay** e **ID del relay** si possono aggiungere in seguito, sempre in **A mano**; vedi
[Cambiare l’accesso](page:manage-access#change).

Senza installazione sul portatile basta un browser; vedi [La finestra nel browser](page:browser).

## Privacy {#privacy}

La connessione è cifrata tra finestra e core. Il relay non conosce chiavi e non può leggere né nominativi né testi né file. Esso tratta:

- gli indirizzi IP di entrambi i computer,
- l’ID del relay,
- collegamento e scollegamento, inizio e durata delle sessioni e la quantità di dati,
- nome e versione dei programmi su entrambi i lati e se provengono da una versione pubblicata di Paxon.

Chi conosce l’ID del relay può stabilire se il core è collegato, ma senza chiave non può raggiungerlo. I dettagli sul relay pubblico sono
nella sua [informativa sulla privacy](https://paxon.app/it/privacy.html#relay).

## Limiti del relay pubblico {#limits}

| Grandezza | Limite |
|---|---|
| Sessioni contemporanee per core | 8 |
| Velocità dati per sessione e direzione | 256 kbit/s |
| Quantità di dati per core e giorno (UTC) | 200 MB |

Per il traffico packet è sufficiente; per grandi trasferimenti di file tra i computer è preferibile la via diretta.

## Risoluzione dei problemi {#trouble}

«Non connesso al relay»
:   Il messaggio indica il motivo. Controlla accesso a Internet, DNS e indirizzo del relay; inizia con `wss://`. Il core ritenta da sé il
    collegamento.

«L’altro computer non è raggiungibile»
:   Il computer radio non è collegato al relay o è spento. Senza una modalità in background Paxon lì termina con l’ultima finestra.

«L’ID del relay non è valido»
:   L’ID è composto da 26 caratteri. Prendilo dalla finestra di dialogo **Raggiungibile da altri computer** del computer radio.
