Ohne grafische Oberfläche läuft PaxNet im Programm `paxon-core` als Dienst. Paket, Dienst und Zugang vom Laptop beschreibt
[Server und Raspberry Pi](page:server); diese Seite behandelt den Knoten.

## Einrichten im Dialog {#setup}

```
sudo paxon-core --setup-paxnet
```

Der Befehl fragt auf Deutsch oder Englisch Rufzeichen und SSIDs, Ports, Nachbarn, Texte, Sysop-Passwort und den Zugang für andere Rechner
ab. Enter übernimmt die Vorgabe in Klammern. Erst am Ende wird geschrieben und der Dienst neu gestartet. Ein weiterer Aufruf ändert die
vorhandenen Einstellungen.

Alternativ richtest du den Knoten vom Laptop aus unter **Extras › PaxNet** ein.

## Einstellungsdatei {#file}

```
sudo paxon-core --edit
```

öffnet `/var/lib/paxon/paxon.toml` und prüft die Datei vor der Übernahme. PaxNet ist darin ein Gerät mit `type = "node"`:

```toml
[[devices]]
type = "axudp"
host = "db0abc.example.org"
name = "DB0ABC"

[[devices]]
type = "node"
call = "DB0XYZ"
ssid_high = 3
greeting = "Digipeater Musterberg"
port_numbers = ["1 AXUDP10093 DB0ABC"]
links = ["1 DB0ABC"]
```

- `port_numbers` ordnet den Namen der Ports Nummern zu. Die Namen gibt `paxon-core --check --system` aus: erst die Geräte eintragen, dann
  prüfen, dann die Namen übernehmen.
- Serielle Schnittstellen gehören mit ihrem dauerhaften Namen aus `/dev/serial/by-id` in die Datei; `paxon-core --list-devices` listet sie.
- Der Core schreibt die Datei neu. Kommentare gehen dabei verloren.

Alle Schlüssel und Beispiele für AXUDP, KISS und zwei Funkkanäle mit Mailbox enthält die
[Anleitung im Quelltext](https://github.com/udvlp/Paxon-NT/blob/main/PAXNET.de.md). Sie liegt auch dem Paket bei.

## Rechte und Ports {#rights}

| Gerät | Erforderlich |
|---|---|
| AXUDP | UDP-Port in der Firewall, zum Beispiel `sudo ufw allow 10093/udp`; hinter NAT eine Portweiterleitung |
| AXIP | `CAP_NET_RAW` |
| IPKISS | `CAP_NET_BIND_SERVICE` für UDP-Port 93, mit AXIP `CAP_NET_RAW` |

Rechte erhält der Dienst mit `sudo systemctl edit paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Danach startest du ihn mit `sudo systemctl restart paxon-core.service` neu.

## Zustand {#status}

```
sudo paxon-core --status
```

nennt Ports, Nachbarn, Zahl der Ziele und verbundene Stationen. Der Exit-Code ist 0 bei fehlerfreiem Betrieb; mit `--json` eignet sich die
Ausgabe für eine Überwachung.

## Prompt im Terminal {#node}

```
sudo paxon-core --node DL1ABC
```

verbindet dich unter deinem Rufzeichen mit dem Knoten, ohne Passwort als [Sysop](page:paxnet-sysop#commands). `QUIT` oder Strg+D beendet die
Verbindung. Mitglieder der Gruppe `paxon` benötigen für beide Befehle kein `sudo`.

## Fehlersuche {#trouble}

`paxon-core --check --system` meldet Tippfehler, nicht lesbare Zeilen, unbekannte Ports und fehlende Rechte
:   Der Exit-Code ist 0, wenn nichts zu beanstanden ist.

Der Knoten startet nicht
:   `journalctl -u paxon-core -n 50` zeigt die Ursache, meist ein Port, dessen Gerät fehlt, oder ein Fehler in der Datei.
