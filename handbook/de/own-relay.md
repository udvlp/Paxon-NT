`paxon-relay` ist ein eigenständiges Serverprogramm für den [Zugriff über ein Relay](page:relay). Es verbindet Core und Fenster und reicht
deren verschlüsselte Daten weiter. Es speichert nichts auf der Festplatte und kennt keine Benutzerkonten.

## Voraussetzungen {#needs}

- Linux-Server mit systemd, `x86_64` oder `aarch64`, aus dem Internet erreichbar.
- DNS-Name und TLS-Zertifikat, etwa `relay.example.org`.
- Reverse Proxy, zum Beispiel Caddy oder Apache. Das Relay selbst spricht unverschlüsselte WebSockets.

## Installieren {#install}

Das Relay hat eigene Versionen mit den Tags `relay-v…` auf der [Release-Seite](https://github.com/udvlp/Paxon-NT/releases). Lade
`paxon-relay-<version>-linux-x86_64.tar.gz` oder `-aarch64.tar.gz`, prüfe das Archiv mit `SHA256SUMS.txt` und führe im entpackten Ordner
aus:

```
sudo install -m 755 paxon-relay /usr/local/bin/
sudo install -D -m 644 relay.toml /etc/paxon-relay/relay.toml
sudo install -m 644 paxon-relay.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now paxon-relay
```

Das Relay lauscht auf `127.0.0.1:8080` unter einem eigenen, beim Start angelegten Benutzer. Eine andere Adresse legst du mit
`sudo systemctl edit paxon-relay` in `ExecStart` fest; `--listen` in der Unit hat Vorrang vor `listen` in der Datei.

## Reverse Proxy {#proxy}

Caddy:

```
relay.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

Apache mit den Modulen `proxy`, `proxy_http` und `ssl`:

```
<VirtualHost *:443>
    ServerName relay.example.org
    SSLEngine on
    SSLCertificateFile /path/to/fullchain.pem
    SSLCertificateKeyFile /path/to/privkey.pem
    ProxyPass / http://127.0.0.1:8080/ upgrade=websocket timeout=660
</VirtualHost>
```

Ohne `timeout=660` beendet Apache ruhende Sitzungen nach seinem allgemeinen `Timeout`, häufig 60 Sekunden.

Setze in `/etc/paxon-relay/relay.toml` außerdem `trust_proxy = true` und starte das Relay neu. Die Grenzen je Adresse gelten dann für die
Clients und nicht für den Proxy.

## In Paxon eintragen {#paxon}

1. Klicke auf dem Funkrechner unter **Von anderen Rechnern erreichbar** auf **Mehr**.
2. Trag `wss://relay.example.org` ein und klicke auf **Übernehmen**. Ohne Fenster:
   `sudo paxon-core --system --relay wss://relay.example.org`.
3. Erteile die Zugänge neu oder ändere auf den übrigen Rechnern die Relay-Adresse unter [Zugang ändern](page:manage-access#change).

Schlüssel und Relay-Kennung bleiben beim Wechsel des Relays gültig.

## Grenzen {#limits}

Die Vorgaben stehen auskommentiert in `relay.toml`. Die wichtigsten Werte im Abschnitt `[limits]`:

| Schlüssel | Vorgabe | Bedeutung |
|---|---|---|
| `sessions_per_core` | 8 | gleichzeitige Sitzungen je Core |
| `session_bytes_per_second` | 32000 | Datenrate je Richtung in Byte/s, 0 = unbegrenzt |
| `core_bytes_per_day` | 200000000 | Datenmenge je Core und Tag (UTC) in Byte, 0 = unbegrenzt |
| `session_idle_ms` | 600000 | Ende einer ruhenden Sitzung |
| `cores_per_ip` | 16 | Cores je Adresse |
| `logins_per_ip` | 30 | Anmeldungen je Adresse in 10 Minuten |
| `failures_per_ip` | 20 | Fehlversuche je Adresse in 10 Minuten |

Der Abschnitt `[push]` betrifft nur Benachrichtigungen der App und bleibt leer.

## Überwachung und Aktualisierung {#monitoring}

- `https://relay.example.org/health` antwortet mit `ok`, die Startseite nennt die Version.
- `journalctl -u paxon-relay -f` zeigt Anmeldungen, Sitzungen und stündliche Zähler, jedoch weder Inhalte noch IP-Adressen.
  `PAXON_RELAY_LOG=debug` in der Unit ergänzt abgewiesene Verbindungen.
- Zum Aktualisieren ersetzt du `/usr/local/bin/paxon-relay` und führst `sudo systemctl restart paxon-relay` aus. Laufende Sitzungen enden;
  Core und Fenster verbinden sich selbst neu.

## Fehlersuche {#trouble}

`502 Bad Gateway`
:   Das Relay läuft nicht oder lauscht auf einer anderen Adresse als im Proxy angegeben.

Startseite erreichbar, Core meldet sich nicht an
:   Der Proxy reicht den WebSocket-Upgrade nicht durch. Bei Apache ist `upgrade=websocket` in `ProxyPass` erforderlich.

Sitzungen enden nach einer Minute
:   `timeout=660` fehlt.

Rechner werden zeitweise abgewiesen
:   Ohne `trust_proxy = true` zählen alle Clients als eine Adresse und erreichen gemeinsam die Grenzen.
