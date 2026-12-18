# Running the Paxon relay

`paxon-relay` lets a client reach a Paxon core behind NAT: both connect outward to the relay,
which pairs them and passes their end-to-end encrypted bytes through. It never sees plaintext,
keeps nothing on disk and has no accounts. It is a plain program, not part of the Paxon
packages.

## Build

```
cargo build --release --locked -p paxon-relay
```

The binary is `target/release/paxon-relay`. For a Raspberry Pi or another ARM server build on it
or cross-build for `aarch64-unknown-linux-gnu`.

## Install with systemd

```
sudo install -m 755 target/release/paxon-relay /usr/local/bin/
sudo install -D -m 644 packaging/relay/relay.toml /etc/paxon-relay/relay.toml
sudo install -m 644 packaging/relay/paxon-relay.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now paxon-relay
journalctl -u paxon-relay -f
```

The unit runs it as a user of its own made at start (`DynamicUser`), reading
`/etc/paxon-relay/relay.toml` and listening on `127.0.0.1:8080`; change `--listen` in the unit
(`systemctl edit paxon-relay`) or `listen` in the file. The relay needs no data directory.

## TLS

Clients connect with `wss://`, so put a reverse proxy with a certificate in front, for example
Caddy:

```
relay.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

and set `trust_proxy = true` in `relay.toml`, so that the limits count the clients' addresses
and not the proxy's.

## Monitoring

`GET /health` answers `ok`. The log (stderr, the journal) has connection events and, every hour,
the counters; never contents and never addresses. `PAXON_RELAY_LOG=debug` adds the refusals.
