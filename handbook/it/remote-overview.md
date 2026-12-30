Se usi Paxon su un solo computer, questa parte non ti serve.

Paxon è composto da due programmi: il *core* (`paxon-core`) gestisce dispositivi e connessioni, la *finestra* (`paxon`) li mostra e riceve
l’input. Su un singolo computer la finestra avvia il core da sé. Nell’uso a distanza il core gira sul *computer radio*, la finestra su un
altro computer, in questa parte il *portatile*.

![Il core sul computer radio, la finestra sul portatile](drawing:remote)

## Suddivisione {#where}

| Funzione | Luogo |
|---|---|
| Dispositivi, scheda audio e PTT del soundmodem | computer radio |
| Nominativi, canali, testi, beacon, comandi remoti | computer radio |
| Connessioni, testo delle console, monitor | computer radio |
| Database delle stazioni, password, verifica delle firme PGP | computer radio |
| Cartella di ricezione e file incompleti | computer radio |
| Server KISS e AGWPE | computer radio |
| Aspetto, lingua dell’interfaccia, posizioni delle finestre | portatile |
| Suoni e notifiche | portatile |
| Aree di input, separate per ogni computer radio | portatile |
| Chiavi PGP private, firma | portatile |
| Registrazione del monitor per Wireshark | portatile |

Le finestre di dialogo sono le stesse dell’uso locale. **Strumenti › Impostazioni** modifica quindi le impostazioni del computer radio, a
eccezione di aspetto, suoni e notifiche.

## Vie verso il computer radio {#ways}

| Situazione | Pagina |
|---|---|
| Entrambi i computer nella stessa rete o direttamente raggiungibili via VPN o HAMNET | [Nella rete locale](page:lan) |
| Computer radio dietro NAT, nessun inoltro di porte | [Tramite il relay](page:relay) |
| Computer senza Paxon installato, solo con un browser | [La finestra nel browser](page:browser) |
| Computer radio senza interfaccia grafica | [Server e Raspberry Pi](page:server) |
| Relay gestito in proprio | [Relay proprio](page:own-relay) |

LAN e relay non si escludono: un accesso con indirizzo e relay usa l’indirizzo se è raggiungibile, altrimenti il relay.

## Requisiti {#needs}

- Paxon NT su entrambi i computer, possibilmente nella stessa versione. Per le differenze vedi [Versioni](page:manage-access#versions).
- Il core gira sul computer radio, anche se lì nessuno ha effettuato l’accesso o non è aperta alcuna finestra. La modalità si stabilisce in
  [Funzionamento senza finestra](page:without-window).
- Una chiave propria per ogni computer che accede.

Linux, macOS e Windows si possono combinare a piacere.

## Sicurezza {#security}

Per impostazione predefinita il core è raggiungibile solo dal proprio computer. Lo si apre agli altri nella finestra di dialogo
**Raggiungibile da altri computer**.

- Ogni connessione è cifrata end-to-end con la chiave del computer, anche nella LAN e tramite il relay.
- Dopo cinque tentativi falliti il core respinge per un minuto l’indirizzo interessato.
- Una chiave bloccata perde subito la sua validità.

::: warning
Una chiave concede l’accesso completo: trasmettere con il tuo nominativo, tutte le impostazioni e la lettura di ogni file a cui il core può
accedere, esclusi i file delle chiavi. Non esistono accessi limitati.
:::
