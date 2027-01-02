`paxon-relay` is a separate server program for [access over a relay](page:relay). It connects core and window and passes their encrypted data
on. It stores nothing on disk and has no user accounts.

## Requirements {#needs}

- Linux server with systemd, `x86_64` or `aarch64`, reachable from the internet.
- DNS name and TLS certificate, `relay.example.org` for example.
- Reverse proxy, such as Caddy or Apache. The relay itself speaks unencrypted WebSockets.

## Installing {#install}

The relay has versions of its own with the tags `relay-v…` on the [release page](https://github.com/udvlp/Paxon-NT/releases). Download
`paxon-relay-<version>-linux-x86_64.tar.gz` or `-aarch64.tar.gz`, verify the archive with `SHA256SUMS.txt` and run in the unpacked folder:

```
sudo install -m 755 paxon-relay /usr/local/bin/
sudo install -D -m 644 relay.toml /etc/paxon-relay/relay.toml
sudo install -m 644 paxon-relay.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now paxon-relay
```

The relay listens on `127.0.0.1:8080` under a user of its own created at the start. Another address is set in `ExecStart` with
`sudo systemctl edit paxon-relay`; `--listen` in the unit takes precedence over `listen` in the file.

## Reverse proxy {#proxy}

Caddy:

```
relay.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

Apache with the modules `proxy`, `proxy_http` and `ssl`:

```
<VirtualHost *:443>
    ServerName relay.example.org
    SSLEngine on
    SSLCertificateFile /path/to/fullchain.pem
    SSLCertificateKeyFile /path/to/privkey.pem
    ProxyPass / http://127.0.0.1:8080/ upgrade=websocket timeout=660
</VirtualHost>
```

Without `timeout=660` Apache ends idle sessions after its general `Timeout`, often 60 seconds.

In addition set `trust_proxy = true` in `/etc/paxon-relay/relay.toml` and restart the relay. The limits per address then apply to the clients
and not to the proxy.

## Entering it in Paxon {#paxon}

1. On the radio computer, click **More** under **Reachable from other computers**.
2. Enter `wss://relay.example.org` and click **Apply**. Without a window: `sudo paxon-core --system --relay wss://relay.example.org`.
3. Grant the accesses again, or change the relay address on the other computers as described in
   [Changing the access](page:manage-access#change).

Keys and relay ID remain valid when the relay is changed.

## Limits {#limits}

The defaults are in `relay.toml`, commented out. The most important values in the section `[limits]`:

| Key | Default | Meaning |
|---|---|---|
| `sessions_per_core` | 8 | simultaneous sessions per core |
| `session_bytes_per_second` | 32000 | data rate per direction in bytes/s, 0 = unlimited |
| `core_bytes_per_day` | 200000000 | amount of data per core and day (UTC) in bytes, 0 = unlimited |
| `session_idle_ms` | 600000 | end of an idle session |
| `cores_per_ip` | 16 | cores per address |
| `logins_per_ip` | 30 | logins per address in 10 minutes |
| `failures_per_ip` | 20 | failed attempts per address in 10 minutes |

The section `[push]` concerns notifications of the app only and stays empty.

## Monitoring and update {#monitoring}

- `https://relay.example.org/health` answers `ok`, the start page names the version.
- `journalctl -u paxon-relay -f` shows logins, sessions and hourly counters, but neither contents nor IP addresses.
  `PAXON_RELAY_LOG=debug` in the unit adds rejected connections.
- To update, replace `/usr/local/bin/paxon-relay` and run `sudo systemctl restart paxon-relay`. Sessions in progress end; core and window
  reconnect by themselves.

## Troubleshooting {#trouble}

`502 Bad Gateway`
:   The relay is not running or listens on another address than the one given in the proxy.

The start page can be reached, the core does not log in
:   The proxy does not pass the WebSocket upgrade through. With Apache, `upgrade=websocket` in `ProxyPass` is required.

Sessions end after one minute
:   `timeout=660` is missing.

Computers are rejected at times
:   Without `trust_proxy = true` all clients count as one address and reach the limits together.
