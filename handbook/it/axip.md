AXIP trasporta i frame AX.25 direttamente in pacchetti IP (protocollo 93, RFC 1226), senza UDP e senza porte. I router con NAT di solito non
inoltrano il protocollo; è quindi preferibile [AXUDP](page:axudp), se la stazione remota lo supporta.

## Stazioni remote adatte {#hardware}

| Software della stazione remota | Nota |
|---|---|
| (X)NET | supporta anche AXUDP |
| LinBPQ e BPQ32 | supportano anche AXUDP |
| JNOS | |
| `ax25ipd` su Linux | supporta anche AXUDP |

Le indicazioni si basano sulle descrizioni dei programmi; non tutti sono stati provati con Paxon NT.

## Requisiti {#needs}

- indirizzi IPv4 di entrambi i lati,
- una tratta senza NAT, per esempio nella propria rete o in HAMNET,
- il [permesso](page:axip#rights) per i raw socket.

## Configurazione {#setup}

1. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `AXIP`.
2. Inserisci **Stazione remota** e **Nome**. Per ogni stazione remota è possibile un solo dispositivo, perché essa viene riconosciuta solo
   dall’indirizzo.
3. Fai clic su **OK** e poi su **Applica**.

## Permesso {#rights}

| Sistema | Necessario |
|---|---|
| Linux | `CAP_NET_RAW` per `paxon-core` |
| macOS | root; con Paxon non disponibile, usa AXUDP |
| Windows | avvio con «Esegui come amministratore» e una regola del firewall |

Linux:

```
sudo setcap cap_net_raw+ep /usr/bin/paxon-core
```

La capability vale per tutti gli utenti del computer e va impostata di nuovo dopo ogni aggiornamento. Poi riavvia Paxon.

Se Paxon funziona [dall’avvio del computer](page:without-window#system-service), `setcap` non ha effetto. Apri invece
`sudo systemctl edit paxon-core.service`, inserisci queste righe e riavvia con `sudo systemctl restart paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Su Windows AXIP non è possibile in questa modalità, perché l’account `LocalService` non ha diritti di amministratore.

Windows, in un prompt dei comandi con diritti di amministratore e con l’indirizzo della stazione remota:

```
netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=192.0.2.20
```

## Risoluzione dei problemi {#trouble}

«AXIP richiede …»
:   Manca il [permesso](page:axip#rights). Gli altri dispositivi non ne sono interessati.

«Un altro dispositivo AXIP ha già la stazione remota …»
:   Due dispositivi hanno la stessa stazione remota.

**Pronto**, ma nessuna ricezione
:   Un router o un firewall sulla tratta scarta il protocollo 93. Se possibile, passa ad AXUDP.
