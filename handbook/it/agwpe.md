Tramite il protocollo TCP dell’AGW Packet Engine Paxon usa i canali radio di altri programmi. Vengono scambiati frame AX.25 completi; il layer
2 gira in Paxon.

## Programmi adatti {#hardware}

| Programma | Porta TCP |
|---|---|
| AGW Packet Engine e Packet Engine Pro | 8000 |
| SoundModem di UZ7HO | 8000, da attivare nelle sue impostazioni |
| Dire Wolf | 8000; è preferibile il tipo di dispositivo [Direwolf](page:direwolf) |

Se un programma offre anche KISS su TCP, è preferibile [KISS](page:direwolf#hardware).

Il tipo di dispositivo non è ancora stato provato con un vero server AGWPE; i riscontri sono benvenuti.

## Requisiti {#needs}

- un programma configurato con server AGWPE,
- il suo indirizzo e la sua porta TCP.

## Configurazione {#setup}

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `AGWPE`.
2. Inserisci **Host** e **Porta TCP**; `localhost` indica il proprio computer.
3. Scegli in **Porta radio del server** il canale radio, a partire da 1.
4. Fai clic su **OK** e poi su **Applica**.

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Porta radio del server** | canale radio nell’altro programma; un dispositivo per canale |
| **Utente**, **Password** | solo se il server richiede un accesso |

TXDELAY e accesso al canale si impostano nell’altro programma.

::: warning
Utente e password vengono trasmessi in chiaro. Usali solo in reti affidabili e non per altri accessi.
:::

## Risoluzione dei problemi {#trouble}

«Il server non risponde (controllare utente e password)»
:   L’accesso manca o è stato rifiutato.

«Il server non ha una porta radio …»
:   La **Porta radio del server** è superiore al numero dei suoi canali.

«Non è un server AGWPE (controllare la porta TCP)»
:   Alla porta risponde un altro programma, spesso il server KISS sulla 8001.

Il dispositivo non diventa pronto
:   Paxon ritenta ogni 5 secondi, lo stato indica il motivo. Controlla che il programma sia in esecuzione e che il suo server AGWPE sia
    attivato. Su un altro computer il firewall deve ammettere la porta.
