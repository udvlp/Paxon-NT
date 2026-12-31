# Running the Paxon relay

`paxon-relay` lets a client reach a Paxon core behind NAT: both connect outward to the relay,
which pairs them and passes their end-to-end encrypted bytes through. It never sees plaintext,
keeps nothing on disk and has no accounts. It is a plain program, not part of the Paxon
packages.

What it tells: whoever knows a core's ID (it is in the access line and its QR code) can ask the
relay for a session and so learn whether that core is online now, though not reach it without
a client's key.

## Get it

The relay has its own version and its own releases, tagged `relay-v<version>` (apart from the
program's `v4.0.…`). Each has `paxon-relay-<version>-linux-x86_64.tar.gz` and
`paxon-relay-<version>-linux-aarch64.tar.gz` (a Raspberry Pi with a 64-bit system or another ARM
server): the program, this file, `relay.toml` and `paxon-relay.service`. Check the archive
against the release's `SHA256SUMS.txt`. Or build it from source:

```
cargo build --release --locked -p paxon-relay
```

The binary is then `target/release/paxon-relay` (`packaging/relay/build.sh` makes the archive).

## Install with systemd

In the unpacked archive (from source: the files in `packaging/relay` and the binary):

```
sudo install -m 755 paxon-relay /usr/local/bin/
sudo install -D -m 644 relay.toml /etc/paxon-relay/relay.toml
sudo install -m 644 paxon-relay.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now paxon-relay
journalctl -u paxon-relay -f
```

An update replaces `/usr/local/bin/paxon-relay` and runs `sudo systemctl restart paxon-relay`;
the sessions through the relay end with the restart (it keeps no state).

The unit runs it as a user of its own made at start (`DynamicUser`), reading
`/etc/paxon-relay/relay.toml` and listening on `127.0.0.1:8080`. The unit gives `--listen`,
which wins over `listen` in the file: change the address in the unit (`systemctl edit
paxon-relay`, a new `ExecStart=`). The relay needs no data directory.

## TLS

Clients connect with `wss://`, so put a reverse proxy with a certificate in front, for example
Caddy:

```
relay.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

or Apache (modules `proxy`, `proxy_http`, `ssl`):

```
<VirtualHost *:443>
    ServerName relay.example.org
    SSLEngine on
    SSLCertificateFile /path/to/fullchain.pem
    SSLCertificateKeyFile /path/to/privkey.pem
    ProxyPass / http://127.0.0.1:8080/ upgrade=websocket timeout=660
</VirtualHost>
```

`timeout=660` matters: without it Apache's `Timeout` (often 60 s) ends a quiet session; the relay
ends idle sessions itself after `session_idle_ms` (600 s). Either way, set `trust_proxy = true`
in `relay.toml`, so that the limits count the clients' addresses and not the proxy's.

## Notifications

A relay with access to Firebase Cloud Messaging passes notifications of the cores on to the app
(Android, and iOS through Apple) while it is not connected. The content is encrypted between
core and phone: the relay, Google and Apple learn the device and the time, never the callsign or
the text. The relay keeps no device tokens. The app only takes notifications of the Firebase
project it was built with, so this is for whoever publishes the app; every other relay leaves
`[push]` alone.

Put the JSON file of the project's service account on the server, readable by root only, and
hand it to the unit as a credential (`systemctl edit paxon-relay`):

```
[Service]
LoadCredential=firebase.json:/etc/paxon-relay-firebase.json
```

and in `relay.toml`:

```
[push]
service_account = "/run/credentials/paxon-relay.service/firebase.json"
```

The log says `notifications are passed on` at the start, and why one was lost.

## Programs

Cores and clients from 4.0.4070 on name their program and version when they log in or connect; the
log shows them:

```
core 34n5lz logged in, Paxon NT 4.0.4070 (release build)
session ljnfws of core 34n5lz: client Paxon NT 4.0.4070 (not a release build)
programs since the start: cores 5 release, 1 unsealed, 0 other, 3 not named; clients ...
```

- `release`: built by the release workflow of Paxon, which seals the name with a secret key.
- `unsealed`: calls itself Paxon without the seal: built from the source by somebody else (also by
  the PKGBUILD), or a fork that keeps the name.
- `other`: has another name.
- `not named`: Paxon before 4.0.4070 and the app.

Nobody is turned away for it, and it proves nothing: the key lies in every released program, and
whoever takes it out of one can seal as well.

Only whoever makes the releases can tell `release` from `unsealed`. The key is 64 hexadecimal digits:
the secret `PAXON_BUILD_KEY` of the GitHub repository, and a line of a file on the server, readable
by root only, handed to the unit as a credential (`systemctl edit paxon-relay`):

```
[Service]
LoadCredential=build-keys:/etc/paxon-relay-build-keys
```

and in `relay.toml`:

```
[builds]
key_file = "/run/credentials/paxon-relay.service/build-keys"
```

For a new key add a line and change the secret; the old line stays as long as its releases are used.
Without a key file the log shows names and versions only.

## Monitoring

`GET /health` answers `ok`; `GET /` shows a plain page with the relay's version, other
requests without a WebSocket upgrade get 404. The log (stderr, the journal) has connection
events and, every hour, the counters; never contents and never addresses.
`PAXON_RELAY_LOG=debug` adds the refusals.

`session ... of core ... is not of Paxon` names a session that does not begin as Paxon's do (in
clear text, `PXNT`): other software uses the relay for data of its own. The session goes on; the
hourly line counts such sessions. Software that imitates this beginning is not recognised.
