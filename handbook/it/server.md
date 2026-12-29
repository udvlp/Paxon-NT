Su un computer senza interfaccia grafica basta il core. Lo si comanda con la finestra di un altro computer. Questa pagina descrive la
configurazione su Linux, per esempio su un Raspberry Pi accanto alla radio.

## Requisiti {#needs}

- Linux con systemd, 64 bit (`amd64`, `arm64`) o 32 bit (`i386`, `armhf`).
- Debian da 12 (`armhf` da 13), Raspberry Pi OS da «bookworm» (32 bit da «trixie»), Ubuntu da 22.04 o un’altra distribuzione con glibc
  da 2.35.
- Accesso via SSH o console con diritti di amministratore.
- Paxon con finestra su un secondo computer.

## Installare il pacchetto {#install}

Scarica il pacchetto `paxon-core` dalla [pagina delle release](https://github.com/udvlp/Paxon-NT/releases/latest). L’architettura è indicata da
`dpkg --print-architecture`; Raspberry Pi OS a 64 bit è `arm64`.

| Sistema | Comando |
|---|---|
| Debian, Ubuntu, Raspberry Pi OS | `sudo apt install ./paxon-core_<version>_arm64.deb` |
| Fedora | `sudo dnf install ./paxon-core-<version>-1.x86_64.rpm` |
| Arch Linux, Manjaro | `sudo pacman -U paxon-core-<version>-1-x86_64.pkg.tar.zst` |

Il pacchetto crea l’account `paxon` e la cartella dei dati `/var/lib/paxon`. Il servizio non è ancora attivato.

## Attivare il servizio {#service}

::: since 4.0.4060
La via breve chiede l’accesso per altri computer e attiva il servizio:

```
sudo paxon-core --setup-core
```

Alla domanda sull’accesso rispondi `l` per la rete locale, `r` per il relay o `b` per entrambi. Alla fine compaiono la chiave, la riga di
accesso, il codice QR e l’indirizzo per il portatile; prosegui lì con [Aggiungi un altro computer](page:lan#laptop). Se è attivo un firewall,
apri la porta indicata, vedi [Accesso dalla rete locale](page:server#network). Una nuova esecuzione modifica l’accesso. I dispositivi e PaxNet restano
come sono.

I singoli passi a mano:
:::

```
sudo paxon-core --install-service --system
sudo paxon-core --status
```

Il core è in funzione subito e dopo ogni avvio del sistema. Il tuo account viene aggiunto al gruppo `paxon`; dopo un nuovo accesso per
`--status` non serve più `sudo`.

## Accesso dalla rete locale {#network}

1. Apri le impostazioni con `sudo paxon-core --edit` e inserisci indirizzo e porta:

    ```toml
    [general]
    listen = "0.0.0.0:7040"
    ```

    `0.0.0.0` indica tutte le reti del computer, un singolo indirizzo solo la rispettiva rete. Senza porta vale 7040, senza `listen` è ammesso
    solo questo computer. Il core in funzione adotta una modifica della riga anche senza riavvio. Dopo il salvataggio `--edit` controlla il
    file e riavvia il servizio.

2. Se è attivo un firewall, apri la porta: `sudo ufw allow 7040/tcp`.

3. Autorizza il portatile:

    ```
    sudo paxon-core --system --add-client laptop --qr
    ```

L’output contiene la chiave, la riga di accesso e il codice QR. Sul portatile segue
[Aggiungi un altro computer](page:lan#laptop) con l’indirizzo del server.

## Accesso tramite il relay {#relay}

```
sudo paxon-core --system --relay wss://relay.paxon.app
sudo paxon-core --system --add-client laptop --qr
```

`listen` e un inoltro di porte non sono necessari. Il primo comando stampa l’ID del relay; eseguilo prima di `--add-client`, in modo che la riga
di accesso contenga il relay. `--relay off` lo disattiva. Per la privacy vedi [Tramite il relay](page:relay#privacy).

## Server per altri programmi {#programs}

Senza finestra i [server KISS e AGWPE](page:other-programs) si attivano nel file delle impostazioni:

```toml
[programs.kiss]
on = true
port = 8001
network = true
allowed = ["192.168.1.20"]
```

`[programs.agwpe]` ha le stesse chiavi, la porta predefinita è 8000. `network` apre il server ad altri computer, `allowed` lo limita a indirizzi
o reti, `radio` a un canale radio con il nome indicato da `--check`, e `sent = true` fornisce ai programmi anche i frame trasmessi. `--status`
mostra lo stato dei server.

## Gestire gli accessi {#clients}

| Comando | Effetto |
|---|---|
| `sudo paxon-core --system --clients` | elenca nome, data dell’autorizzazione e ultima connessione |
| `sudo paxon-core --system --remove-client laptop` | blocca la chiave |
| `sudo paxon-core --system --add-client laptop` | genera una nuova chiave, quella vecchia non è più valida |

`--system` indica le impostazioni del servizio. Senza questa opzione i comandi valgono per le impostazioni dell’utente che ha effettuato
l’accesso.

## Configurare i dispositivi {#devices}

Nominativi e dispositivi si configurano dal portatile in **Strumenti › Impostazioni**. Porte seriali, modem e schede audio del server sono
elencati da `paxon-core --list-devices`.

L’account `paxon` appartiene ai gruppi `dialout` (Arch Linux: `uucp`), `audio` e `plugdev`. Se una porta richiede un altro gruppo, indicalo in
`sudo usermod -aG <gruppo> paxon` e riavvia il servizio.

## Backup {#backup}

```
sudo paxon-core --system --backup /root/paxon.zip --with-keys
```

`--with-keys` include password e chiavi in forma cifrata e chiede una password. Per il ripristino il servizio viene fermato. In questo caso
`--with-keys` si riferisce solo alle chiavi per altri computer e per il relay; omettilo se il computer non sostituisce quello del backup:

```
sudo systemctl stop paxon-core
sudo paxon-core --system --restore /root/paxon.zip --with-keys
sudo systemctl start paxon-core
```

## Aggiornamento {#update}

```
sudo paxon-core --install-update latest
```

Il comando scarica i pacchetti della versione più recente, li verifica, li installa e riavvia il servizio. In alternativa
[il portatile aggiorna l’altro lato](page:manage-access#update). Il servizio non si aggiorna da solo. Se il pacchetto viene rimosso, termina.

::: since 4.0.4061
`paxon-core --self-update` incarica il servizio in esecuzione dello stesso aggiornamento e attende che funzioni nella nuova versione. Non
serve `sudo`; basta che il tuo account appartenga al gruppo `paxon`.
:::

## Registro e stato {#log}

| Comando | Output |
|---|---|
| `paxon-core --status` | stato dei dispositivi, con `--json` leggibile da programmi; codice di uscita 0 se funziona senza errori, 1 in caso di guasto, 2 senza un core in funzione |
| `journalctl -u paxon-core -f` | registro continuo |
| `sudo paxon-core --check --system` | controllo delle impostazioni senza modifiche |
| `sudo paxon-core --system --diagnosis problem.zip` | pacchetto di diagnosi senza password |

Tutte le opzioni sono nel [riferimento](page:reference#core).

## Altri sistemi {#other-systems}

| Sistema | Configurazione |
|---|---|
| Linux senza pacchetto | `paxon-core` dal `tar.gz`; AppImage, solo come servizio dell’utente: `./Paxon-<version>-x86_64.AppImage --core --install-service --user` |
| Linux senza systemd | `paxon-core --service --config <file>` avviato dal sistema di init; un [esempio per OpenRC](https://github.com/udvlp/Paxon-NT/blob/main/packaging/linux/paxon-core.openrc) è incluso nel codice sorgente |
| macOS | `/Applications/Paxon.app/Contents/MacOS/paxon-core --install-service` |
| Windows | opzione «Installa Paxon Core come servizio» nel programma di installazione (senza interazione: `/S /SERVICE`); crea anche la regola del firewall per reti private e di dominio |

## Risoluzione dei problemi {#trouble}

`the core does not start without its settings`
:   `paxon.toml` non è leggibile. La riga precedente indica il punto. Correggilo con `sudo paxon-core --edit`; il servizio ritenta l’avvio da
    sé.

`Permission denied` per `paxon.toml`
:   `sudo chown paxon:paxon /var/lib/paxon/paxon.toml`

Il portatile non raggiunge il server
:   Dopo l’avvio il registro contiene «listens for other computers on 0.0.0.0:7040». Se la riga manca, `listen` non è impostato o la porta è
    occupata. Altrimenti blocca un firewall.

Il portatile segnala una chiave sconosciuta
:   L’accesso è stato rilasciato senza `--system` e quindi non vale per il servizio.
