I modem USB di AATiS, il gruppo di lavoro tedesco per radioamatori e telecomunicazioni nella scuola, funzionano come dispositivi HID, senza
driver e senza porta seriale. Layer 2 e accesso al canale girano in Paxon.

## Dispositivi adatti {#hardware}

| Dispositivo | Modalità |
|---|---|
| AATiS AS296 | 1200 baud AFSK, 4800 e 9600 baud FSK |
| AATiS AS607 | come AS296 |

Il ricetrasmettitore PR430 ha un [tipo di dispositivo proprio](page:pr430).

## Requisiti {#needs}

- modem con cavo USB,
- collegamento alla radio; per 4800 e 9600 baud una presa dati con accesso diretto a discriminatore e modulatore.

## Configurazione {#setup}

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `AATiS`.
2. **Modem** resta vuoto se il modem è uno solo, altrimenti sceglilo dall’elenco.
3. Scegli la **Modalità**.
4. Fai clic su **OK** e poi su **Applica**.

| Modalità | Uso |
|---|---|
| `1200` | AFSK, usuale sui 2 m |
| `9600`, `4800` | FSK, usuale sui 70 cm |
| `9600/1200`, `1200/9600` | traffico via satellite con velocità dati diverse per uplink e downlink |

Lo stato indica modem, modalità e versione del firmware.

## Permesso su Linux {#linux}

L’accesso al dispositivo HID richiede una regola udev. I pacchetti per Debian, Fedora e Arch la installano; con il `tar.gz` va copiata a mano,
poi il modem va ricollegato:

```
sudo cp 70-paxon-aatis.rules /etc/udev/rules.d/
```

## Risoluzione dei problemi {#trouble}

Il modem non viene trovato
:   Ricollegalo. Su Linux controlla il [permesso](page:aatis#linux). Nessun altro programma deve avere aperto il modem.

La stazione remota non risponde
:   Controlla linea PTT, deviazione e TXDELAY; il valore predefinito è 25, cioè 250 ms.

Nessuna ricezione
:   Apri lo squelch e controlla la **Modalità**.
