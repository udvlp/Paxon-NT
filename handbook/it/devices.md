Un *dispositivo* collega un canale radio o una stazione remota in rete. Questa pagina descrive ciò che vale per tutti i tipi di dispositivo;
per la scelta del tipo vedi [Scelta del dispositivo](page:choose-device).

![L’elenco dei dispositivi: due sono pronti, uno ha un errore](scene:devices)

## Aggiungere dispositivi {#add}

1. Scegli **Strumenti › Impostazioni › Dispositivi** e fai clic su **Aggiungi** (il più).
2. Scegli il tipo di dispositivo.
3. Imposta le proprietà e conferma con **OK**.
4. Fai clic su **Applica**. Solo ora Paxon apre il dispositivo; il risultato è nella colonna **Stato**.

**Proprietà** riapre le impostazioni. Senza segno di spunta un dispositivo resta nell’elenco, ma è disattivato.

::: since 4.0.4074
TXDELAY, persistenza, slottime, full duplex e i parametri della pagina **AX.25** valgono da **Applica** in poi; le connessioni in corso restano
attive. Con il soundmodem ciò vale anche per il **Livello di trasmissione** e l’enfasi a 2200 Hz. Un modem AATiS e un TNC con IPKISS vengono
riaperti per TXDELAY, persistenza e slottime, e le loro connessioni terminano.

Nessun dispositivo ha più un campo per TXTAIL; la coda dopo l’ultimo frame è sempre 0. Un TNC sa da sé quando è uscito l’ultimo bit; il
soundmodem rilascia il PTT appena la scheda audio ha riprodotto tutto.
:::

## Stato {#status}

| Stato | Significato |
|---|---|
| **Pronto** | dispositivo aperto |
| **Errore** | con indicazione della causa, vedi [Risoluzione dei problemi](page:help#devices) |
| **Disattivato** | segno di spunta non impostato |
| **Inattivo** | appena inserito, non ancora aperto con **Applica** |

L’icona dell’antenna a destra nella barra dei menu riassume lo stato e apre questa pagina.

**Pronto** si riferisce all’interfaccia verso il dispositivo, non alla tratta radio. Con KISS e AXUDP Paxon non si accorge di un partner
muto, perché nessuno dei due protocolli prevede un riscontro.

## Verifica {#check}

::: since 4.0.4066
**Verifica** mostra ciò che Paxon può constatare sul dispositivo scelto senza trasmettere, e lo tiene aggiornato. Sotto l’elenco è indicato
che cosa fare per il punto scelto. Il dispositivo viene verificato come impostato l’ultima volta con **Applica**.

![Verifica di un soundmodem la cui registrazione è saturata](scene:port-check)

| Punto | Che cosa si verifica |
|---|---|
| **Dispositivo** | se l’interfaccia, la scheda audio o la connessione di rete è aperta |
| **TNC** | se il TNC risponde; con KISS e IPKISS lo mostra solo un frame ricevuto |
| **Livello** | con il soundmodem, se l’ultimo frame aveva almeno -30 dB e la registrazione non è né muta né saturata |
| **Canale** | se il canale è occupato senza pause da almeno 3 minuti |
| **Danneggiati** | con il soundmodem, la quota di frame danneggiati, al massimo il 20 %; a partire da 20 frame |
| **Sentito** | il numero di stazioni nell’ultima ora |
| **Durata** | se Maxframe frame da 256 byte durano al massimo 10 s, ma più di TXDELAY |

**in sospeso** significa che il punto non si può (ancora) giudicare.

I dispositivi non segnalano se il PTT commuta. Lo mostra la risposta a un ping: inserisci una stazione e fai clic su **Invia ping**. Paxon
invia allora un frame TEST, vedi [Ping](page:heard-follow#ping). I TNC in hostmode e PC/FlexNet non possono farlo.
:::

## Nome {#name}

Ogni dispositivo può ricevere un **Nome** nelle sue proprietà, per esempio «70 cm» o il nominativo del digipeater. Compare nell’elenco dopo
lo stato e, nella finestra di dialogo **Connetti**, al posto della porta seriale o dell’indirizzo; in hostmode e con PC/FlexNet segue il nome
del canale radio. Un nuovo nome vale da **Applica**, le connessioni in corso restano attive.

## Ordine {#order}

I pulsanti freccia cambiano l’ordine. Esso determina la disposizione nella finestra di dialogo **Connetti** e il numero del
dispositivo nel monitor, a partire da `0`, se al canale radio non è assegnato un altro [numero di porta](page:paxnet-ports#numbers).

::: since 4.0.4070
Un dispositivo si può anche trascinare con il mouse in un altro punto dell’elenco. `Esc` annulla il trascinamento.
:::

## Più dispositivi {#several}

Sono possibili fino a 32 dispositivi. Possono condividere

- una porta UDP locale più dispositivi AXUDP, con stazioni remote diverse,
- una porta seriale più dispositivi KISS, 6PACK o SRP, con numeri diversi ma stesso baud rate e stesso handshake RTS/CTS,
- una [scheda audio](page:soundmodem#shared) più soundmodem, per esempio due radio sul canale sinistro e destro, oppure 1200 e 9600 bit/s
  su una sola.

Altri programmi non possono usare contemporaneamente una porta seriale aperta da Paxon. Per loro Paxon mette a disposizione un
[server KISS e un server AGWPE](page:other-programs).

::: since 4.0.4074
Se due dispositivi sentono lo stesso canale radio, per esempio un soundmodem e il TNC di una radio portatile, risponde solo uno dei due. Una connessione
resta al dispositivo che l’ha accettata; l’altro ascolta. Se il primo non sente più la stazione remota, l’altro accetta la sua terza richiesta
di connessione. Paxon riconosce il canale comune dal fatto che entrambi ricevono gli stessi frame; non c’è nulla da impostare. Fanno eccezione
i dispositivi con un layer 2 proprio (hostmode, FlexNet), perché rispondono da sé.
:::

## Porte seriali {#serial-ports}

Le proprietà elencano le porte presenti. Per trovare un adattatore USB confronta l’elenco prima e dopo averlo collegato.

::: since 4.0.4074
Un dispositivo collegato mentre le proprietà sono aperte compare da solo nell’elenco dopo pochi secondi, comprese le schede audio, i chip
audio per il PTT e i modem AATiS.
:::

| Sistema | Esempio |
|---|---|
| Linux | `/dev/ttyUSB0`, `/dev/ttyACM0` |
| macOS | `/dev/cu.usbserial-1420` |
| Windows | `COM3` |

Su Linux l’utente deve appartenere al gruppo `dialout` (Arch Linux: `uucp`). La modifica vale dal prossimo accesso:

```
sudo usermod -aG dialout $USER
```

## Parametri AX.25 {#ax25}

Per i dispositivi il cui layer 2 gira in Paxon, le proprietà contengono la pagina **AX.25**. I parametri e il loro effetto sono descritti in
[AX.25 e ispettore del collegamento](page:ax25).

## Calibrazione {#calibrate}

**Calibra** trasmette per un minuto, o fino a **Interrompi**, un segnale di prova per regolare la deviazione. È disponibile con
[6PACK](page:sixpack#calibrate), SRP e PR430, quando il dispositivo è in funzione. Con il soundmodem si può scegliere il
[segnale di prova](page:soundmodem#test-signals).

## Estensioni {#extensions}

::: since 4.0.4067
Un’*estensione* aggiunge un modem che non fa parte di Paxon. È una cartella con un programma per ogni sistema operativo:

1. Crea la cartella `extensions` nella [cartella delle impostazioni](page:reference#files), se non esiste ancora.
2. Copiaci la cartella dell’estensione e riapri **Strumenti › Impostazioni**.
3. L’estensione compare ora con il suo nome in **Aggiungi**. Le sue impostazioni sono nella prima pagina delle proprietà.

Il programma viene eseguito con i diritti di Paxon. Usa solo estensioni di provenienza affidabile.

Un [backup](page:backup) non contiene estensioni.
:::

## Rimuovere dispositivi {#remove}

**Rimuovi** (la croce) elimina il dispositivo selezionato. Le connessioni su di esso terminano con **Applica**.
