`paxon-relay` is een zelfstandig serverprogramma voor de [toegang via een relay](page:relay). Het verbindt core en venster en geeft hun
versleutelde gegevens door. Het slaat niets op de schijf op en kent geen gebruikersaccounts.

## Vereisten {#needs}

- Linux-server met systemd, `x86_64` of `aarch64`, bereikbaar vanaf internet.
- DNS-naam en TLS-certificaat, bijvoorbeeld `relay.example.org`.
- Reverse proxy, bijvoorbeeld Caddy of Apache. De relay zelf spreekt onversleutelde WebSockets.

## Installeren {#install}

De relay heeft eigen versies met de tags `relay-v…` op de [releasepagina](https://github.com/udvlp/Paxon-NT/releases). Download
`paxon-relay-<versie>-linux-x86_64.tar.gz` of `-aarch64.tar.gz`, controleer het archief met `SHA256SUMS.txt` en voer in de uitgepakte map
uit:

```
sudo install -m 755 paxon-relay /usr/local/bin/
sudo install -D -m 644 relay.toml /etc/paxon-relay/relay.toml
sudo install -m 644 paxon-relay.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now paxon-relay
```

De relay luistert op `127.0.0.1:8080` onder een eigen gebruiker, die bij de start wordt aangemaakt. Een ander adres leg je met
`sudo systemctl edit paxon-relay` vast in `ExecStart`; `--listen` in de unit gaat voor `listen` in het bestand.

## Reverse proxy {#proxy}

Caddy:

```
relay.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

Apache met de modules `proxy`, `proxy_http` en `ssl`:

```
<VirtualHost *:443>
    ServerName relay.example.org
    SSLEngine on
    SSLCertificateFile /path/to/fullchain.pem
    SSLCertificateKeyFile /path/to/privkey.pem
    ProxyPass / http://127.0.0.1:8080/ upgrade=websocket timeout=660
</VirtualHost>
```

Zonder `timeout=660` beëindigt Apache rustende sessies na zijn algemene `Timeout`, vaak 60 seconden.

Zet in `/etc/paxon-relay/relay.toml` bovendien `trust_proxy = true` en start de relay opnieuw. De limieten per adres gelden dan voor de
clients en niet voor de proxy.

## In Paxon invullen {#paxon}

1. Klik op de radiocomputer onder **Bereikbaar vanaf andere computers** op **Meer**.
2. Vul `wss://relay.example.org` in en klik op **Toepassen**. Zonder venster:
   `sudo paxon-core --system --relay wss://relay.example.org`.
3. Geef de toegang opnieuw of wijzig op de overige computers het relay-adres onder [Toegang wijzigen](page:manage-access#change).

Sleutels en relay-ID blijven bij het wisselen van relay geldig.

## Limieten {#limits}

De standaardwaarden staan als commentaar in `relay.toml`. De belangrijkste waarden in het deel `[limits]`:

| Sleutel | Standaard | Betekenis |
|---|---|---|
| `sessions_per_core` | 8 | gelijktijdige sessies per core |
| `session_bytes_per_second` | 32000 | datasnelheid per richting in byte/s, 0 = onbegrensd |
| `core_bytes_per_day` | 200000000 | hoeveelheid gegevens per core en dag (UTC) in bytes, 0 = onbegrensd |
| `session_idle_ms` | 600000 | einde van een rustende sessie |
| `cores_per_ip` | 16 | cores per adres |
| `logins_per_ip` | 30 | aanmeldingen per adres in 10 minuten |
| `failures_per_ip` | 20 | mislukte pogingen per adres in 10 minuten |

Het deel `[push]` betreft alleen meldingen van de app en blijft leeg.

## Bewaken en bijwerken {#monitoring}

- `https://relay.example.org/health` antwoordt met `ok`, de startpagina noemt de versie.
- `journalctl -u paxon-relay -f` toont aanmeldingen, sessies en tellers per uur, maar geen inhoud en geen IP-adressen.
  `PAXON_RELAY_LOG=debug` in de unit voegt afgewezen verbindingen toe.
- Om bij te werken vervang je `/usr/local/bin/paxon-relay` en voer je `sudo systemctl restart paxon-relay` uit. Lopende sessies eindigen;
  core en venster maken zelf opnieuw verbinding.

## Problemen oplossen {#trouble}

`502 Bad Gateway`
:   De relay draait niet of luistert op een ander adres dan in de proxy is opgegeven.

Startpagina bereikbaar, core meldt zich niet aan
:   De proxy geeft de WebSocket-upgrade niet door. Bij Apache is `upgrade=websocket` in `ProxyPass` vereist.

Sessies eindigen na een minuut
:   `timeout=660` ontbreekt.

Computers worden af en toe afgewezen
:   Zonder `trust_proxy = true` tellen alle clients als één adres en bereiken ze samen de limieten.
