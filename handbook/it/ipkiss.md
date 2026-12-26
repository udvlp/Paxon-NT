IPKISS collega un TNC4e via Ethernet. Ogni porta radio del TNC ha un proprio indirizzo IP e in Paxon è un dispositivo a sé. L’accesso al
canale è nel TNC, il layer 2 in Paxon.

L’implementazione si basa su registrazioni e non è ancora stata provata con un vero TNC; i riscontri sono benvenuti.

## Dispositivi adatti {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC4e di DL4SAI e DL1GJI | con il programma `ipkiss`, fino a tre porte radio |

I TNC seriali su un adattatore di rete parlano invece KISS su TCP e appartengono al tipo di dispositivo [Direwolf](page:direwolf#hardware).

## Requisiti {#needs}

- TNC4e nella stessa rete,
- indirizzo IP di ogni porta radio,
- questo computer come destinazione nella configurazione del TNC; il TNC invia i frame ricevuti solo lì.

## Configurazione {#setup}

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `IPKISS`.
2. Inserisci in **Indirizzo del TNC** l’indirizzo della porta radio.
3. Scegli in **Trasporto** `AXUDP` o `AXIP`, secondo come viene avviato `ipkiss` sul TNC.
4. Fai clic su **OK**, crea allo stesso modo le altre porte radio e poi fai clic su **Applica**.

## Impostazioni {#settings}

| Impostazione | Significato |
|---|---|
| **Trasporto** | `AXUDP` con porta UDP 93 o `AXIP` |
| **Verificare il checksum dei frame** | da disattivare se il TNC gira con `ipkiss -c` |
| **TXDELAY**, **Persistenza**, **Slottime**, **TXTAIL**, **Full duplex** | vengono trasferiti al TNC per ogni porta radio una volta al minuto e dopo un reset |

## Permesso {#rights}

`AXIP` richiede su ogni sistema il permesso per i raw socket, vedi [AXIP](page:axip#rights). `AXUDP` ne richiede uno solo su Linux, perché la
porta 93 è inferiore a 1024:

```
sudo setcap cap_net_bind_service+ep /usr/bin/paxon-core
```

La capability vale per tutti gli utenti del computer e va impostata di nuovo dopo ogni aggiornamento. Poi riavvia Paxon. Se Paxon funziona
[dall’avvio del computer](page:without-window#system-service), vale invece la via tramite `systemctl edit` come per [AXIP](page:axip#rights),
con `CAP_NET_BIND_SERVICE`.

## Risoluzione dei problemi {#trouble}

**Pronto**, ma nessuna ricezione
:   Lo stato si riferisce al socket; Paxon non riconosce un TNC muto. Appena il TNC risponde, lo stato ne indica la versione e il baud rate
    del modem. Controlla lì che questo computer sia inserito come destinazione.

«Datagrammi scartati per checksum (FCS) errato»
:   Il TNC gira con `ipkiss -c`. Disattiva **Verificare il checksum dei frame**.
