`paxon-relay` è un programma server a sé stante per l’[accesso tramite un relay](page:relay). Collega core e finestra e ne inoltra i dati
cifrati. Non salva nulla su disco e non conosce account utente.

## Requisiti {#needs}

- Server Linux con systemd, `x86_64` o `aarch64`, raggiungibile da Internet.
- Nome DNS e certificato TLS, per esempio `relay.example.org`.
- Reverse proxy, per esempio Caddy o Apache. Il relay stesso usa WebSocket non cifrati.

## Installazione {#install}

Il relay ha versioni proprie con i tag `relay-v…` nella [pagina delle release](https://github.com/udvlp/Paxon-NT/releases). Scarica
`paxon-relay-<version>-linux-x86_64.tar.gz` o `-aarch64.tar.gz`, verifica l’archivio con `SHA256SUMS.txt` ed esegui nella cartella estratta:

```
sudo install -m 755 paxon-relay /usr/local/bin/
sudo install -D -m 644 relay.toml /etc/paxon-relay/relay.toml
sudo install -m 644 paxon-relay.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now paxon-relay
```

Il relay è in ascolto su `127.0.0.1:8080` con un utente proprio, creato all’avvio. Un altro indirizzo si stabilisce in `ExecStart` con
`sudo systemctl edit paxon-relay`; `--listen` nell’unità ha la precedenza su `listen` nel file.

## Reverse proxy {#proxy}

Caddy:

```
relay.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

Apache con i moduli `proxy`, `proxy_http` e `ssl`:

```
<VirtualHost *:443>
    ServerName relay.example.org
    SSLEngine on
    SSLCertificateFile /path/to/fullchain.pem
    SSLCertificateKeyFile /path/to/privkey.pem
    ProxyPass / http://127.0.0.1:8080/ upgrade=websocket timeout=660
</VirtualHost>
```

Senza `timeout=660` Apache termina le sessioni inattive dopo il suo `Timeout` generale, spesso 60 secondi.

Imposta inoltre `trust_proxy = true` in `/etc/paxon-relay/relay.toml` e riavvia il relay. I limiti per indirizzo valgono allora per i client e
non per il proxy.

## Inserirlo in Paxon {#paxon}

1. Sul computer radio fai clic su **Altro** in **Raggiungibile da altri computer**.
2. Inserisci `wss://relay.example.org` e fai clic su **Applica**. Senza finestra:
   `sudo paxon-core --system --relay wss://relay.example.org`.
3. Rilascia di nuovo gli accessi, oppure modifica sugli altri computer l’indirizzo del relay come in
   [Cambiare l’accesso](page:manage-access#change).

Chiavi e ID del relay restano validi quando si cambia relay.

## Limiti {#limits}

I valori predefiniti sono in `relay.toml`, commentati. I più importanti nella sezione `[limits]`:

| Chiave | Predefinito | Significato |
|---|---|---|
| `sessions_per_core` | 8 | sessioni contemporanee per core |
| `session_bytes_per_second` | 32000 | velocità dati per direzione in byte/s, 0 = illimitata |
| `core_bytes_per_day` | 200000000 | quantità di dati per core e giorno (UTC) in byte, 0 = illimitata |
| `session_idle_ms` | 600000 | fine di una sessione inattiva |
| `cores_per_ip` | 16 | core per indirizzo |
| `logins_per_ip` | 30 | accessi per indirizzo in 10 minuti |
| `failures_per_ip` | 20 | tentativi falliti per indirizzo in 10 minuti |

La sezione `[push]` riguarda solo le notifiche dell’app e resta vuota.

## Sorveglianza e aggiornamento {#monitoring}

- `https://relay.example.org/health` risponde con `ok`, la pagina iniziale indica la versione.
- `journalctl -u paxon-relay -f` mostra collegamenti, sessioni e contatori orari, ma né contenuti né indirizzi IP.
  `PAXON_RELAY_LOG=debug` nell’unità aggiunge le connessioni respinte.
- Per aggiornare sostituisci `/usr/local/bin/paxon-relay` ed esegui `sudo systemctl restart paxon-relay`. Le sessioni in corso terminano; core e
  finestra si ricollegano da sé.

## Risoluzione dei problemi {#trouble}

`502 Bad Gateway`
:   Il relay non è in funzione o è in ascolto su un indirizzo diverso da quello indicato nel proxy.

La pagina iniziale è raggiungibile, il core non si collega
:   Il proxy non inoltra l’upgrade a WebSocket. Con Apache è necessario `upgrade=websocket` in `ProxyPass`.

Le sessioni terminano dopo un minuto
:   Manca `timeout=660`.

I computer vengono a tratti respinti
:   Senza `trust_proxy = true` tutti i client contano come un solo indirizzo e raggiungono insieme i limiti.
