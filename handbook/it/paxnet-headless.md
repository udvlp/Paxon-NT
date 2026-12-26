Senza interfaccia grafica PaxNet gira nel programma `paxon-core` come servizio. Pacchetto, servizio e accesso dal portatile sono descritti in
[Server e Raspberry Pi](page:server); questa pagina tratta il nodo.

## Configurazione guidata {#setup}

```
sudo paxon-core --setup-paxnet
```

Il comando chiede in tedesco o in inglese nominativo e SSID, porte, vicini, testi, password sysop e l’accesso per altri computer. Invio accetta
il valore predefinito tra parentesi. Solo alla fine le impostazioni vengono scritte e il servizio riavviato. Un’ulteriore esecuzione modifica
le impostazioni esistenti.

In alternativa configuri il nodo dal portatile in **Strumenti › PaxNet**.

## File delle impostazioni {#file}

```
sudo paxon-core --edit
```

apre `/var/lib/paxon/paxon.toml` e controlla il file prima di applicarlo. In esso PaxNet è un dispositivo con `type = "node"`:

```toml
[[devices]]
type = "axudp"
host = "db0abc.example.org"
name = "DB0ABC"

[[devices]]
type = "node"
call = "DB0XYZ"
ssid_high = 3
greeting = "Digipeater Example Hill"
port_numbers = ["1 AXUDP10093 DB0ABC"]
links = ["1 DB0ABC"]
```

- `port_numbers` assegna numeri ai nomi delle porte. I nomi li stampa `paxon-core --check --system`: prima inserisci i dispositivi, poi
  esegui il controllo, poi riprendi i nomi.
- Le porte seriali vanno indicate nel file con il loro nome permanente da `/dev/serial/by-id`; `paxon-core --list-devices` le elenca.
- Il core riscrive il file. I commenti vanno persi.

Tutte le chiavi ed esempi per AXUDP, KISS e due canali radio con BBS sono nella
[guida nel codice sorgente](https://github.com/udvlp/Paxon-NT/blob/main/PAXNET.md). È inclusa anche nel pacchetto.

## Permessi e porte {#rights}

| Dispositivo | Necessario |
|---|---|
| AXUDP | porta UDP nel firewall, per esempio `sudo ufw allow 10093/udp`; dietro NAT un inoltro di porte |
| AXIP | `CAP_NET_RAW` |
| IPKISS | `CAP_NET_BIND_SERVICE` per la porta UDP 93, con AXIP `CAP_NET_RAW` |

Il servizio riceve i permessi con `sudo systemctl edit paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Poi riavvialo con `sudo systemctl restart paxon-core.service`.

## Stato {#status}

```
sudo paxon-core --status
```

indica porte, vicini, numero delle destinazioni e stazioni connesse. Il codice di uscita è 0 se tutto funziona senza errori; con `--json`
l’output è adatto a una sorveglianza automatica.

## Prompt nel terminale {#node}

```
sudo paxon-core --node DL1ABC
```

ti connette al nodo con il tuo nominativo, senza password come [sysop](page:paxnet-sysop#commands). `QUIT` o Ctrl+D chiude la connessione. I
membri del gruppo `paxon` non hanno bisogno di `sudo` per entrambi i comandi.

## Risoluzione dei problemi {#trouble}

`paxon-core --check --system` segnala errori di battitura, righe non leggibili, porte sconosciute e permessi mancanti
:   Il codice di uscita è 0 se non c’è nulla da segnalare.

Il nodo non si avvia
:   `journalctl -u paxon-core -n 50` mostra la causa, di solito una porta il cui dispositivo manca, o un errore nel file.
