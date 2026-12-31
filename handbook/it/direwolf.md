Questo tipo di dispositivo collega Paxon tramite KISS su TCP a Dire Wolf o a un altro modem software, in locale o su un altro computer. Il
layer 2 gira in Paxon.

::: since 4.0.4070
Il tipo di dispositivo si chiama `KISS su TCP`; fino alla versione 4.0.4069 era `Direwolf`.
:::

Per usare semplicemente una scheda audio Dire Wolf non serve; a questo scopo Paxon contiene un proprio [soundmodem](page:soundmodem).

## Programmi adatti {#hardware}

| Programma | Porta TCP |
|---|---|
| Dire Wolf | 8001 |
| SoundModem di UZ7HO | 8100, da attivare nelle sue impostazioni |
| QtSoundModem | secondo le sue impostazioni |
| `ser2net` con un TNC KISS | secondo la sua configurazione |

Il tipo di dispositivo è stato sviluppato per Dire Wolf. Con i programmi stessi non è ancora stato provato.

## Requisiti {#needs}

- un modem software configurato,
- indirizzo e porta TCP del suo server KISS.

## Configurazione {#setup}

![Le proprietà di un dispositivo per KISS su TCP](scene:direwolf)

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `KISS su TCP`.
2. Inserisci in **Host** indirizzo o nome; `localhost` indica il proprio computer.
3. **Porta KISS** sceglie il canale radio del programma, a partire da 0.
4. Fai clic su **OK** e poi su **Applica**.

Da Dire Wolf 1.7 lo stato ne indica la versione. Se il server non è raggiungibile, Paxon ritenta la connessione ogni cinque secondi.

## Avviare Dire Wolf automaticamente {#start}

1. Attiva **Avvia Direwolf se non è in esecuzione su questo computer**.
2. Inserisci in **Programma** il percorso completo, se `direwolf` non è nel percorso di ricerca.
3. Indica in **File di configurazione** il `direwolf.conf`.

Su Windows Dire Wolf gira in una propria finestra di console. Resta in funzione dopo la chiusura di Paxon. Dopo un arresto anomalo Paxon lo
riavvia, al massimo una volta al minuto.

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Invia parametri al TNC** | trasferisce TXDELAY, persistenza e slottime; senza segno di spunta valgono i valori di `direwolf.conf` |
| **TXDELAY** | ritardo dopo il comando del PTT in unità di 10 ms; 30 equivale a 300 ms |

## Risoluzione dei problemi {#trouble}

Il dispositivo non diventa pronto
:   Controlla che il programma sia in esecuzione e che la porta sia giusta; con Dire Wolf si trova in `direwolf.conf` alla voce `KISSPORT`.
    Su un altro computer il firewall deve ammetterla.

Dire Wolf non si avvia
:   Controlla il percorso del programma e avvia Dire Wolf con lo stesso file di configurazione in un terminale per vedere il messaggio di
    errore.

Il trasmettitore non va in trasmissione
:   Il PTT è comandato da Dire Wolf; controlla la riga `PTT` in `direwolf.conf`.
