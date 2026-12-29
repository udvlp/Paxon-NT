Auf einem Rechner ohne grafische Oberfläche genügt der Core. Bedient wird er mit dem Fenster eines anderen Rechners. Diese Seite
beschreibt die Einrichtung unter Linux, zum Beispiel auf einem Raspberry Pi am Funkgerät.

## Voraussetzungen {#needs}

- Linux mit systemd, 64 Bit (`amd64`, `arm64`) oder 32 Bit (`i386`, `armhf`).
- Debian ab 12 (`armhf` ab 13), Raspberry Pi OS ab »bookworm« (32 Bit ab »trixie«), Ubuntu ab 22.04 oder eine andere Distribution
  mit glibc ab 2.35.
- Zugang per SSH oder Konsole mit Administratorrechten.
- Paxon mit Fenster auf einem zweiten Rechner.

## Paket installieren {#install}

Lade das Paket `paxon-core` von der [Release-Seite](https://github.com/udvlp/Paxon-NT/releases/latest). Die Architektur nennt
`dpkg --print-architecture`; Raspberry Pi OS mit 64 Bit ist `arm64`.

| System | Befehl |
|---|---|
| Debian, Ubuntu, Raspberry Pi OS | `sudo apt install ./paxon-core_<version>_arm64.deb` |
| Fedora | `sudo dnf install ./paxon-core-<version>-1.x86_64.rpm` |
| Arch Linux, Manjaro | `sudo pacman -U paxon-core-<version>-1-x86_64.pkg.tar.zst` |

Das Paket legt das Konto `paxon` und den Datenordner `/var/lib/paxon` an. Der Dienst ist danach noch nicht eingeschaltet.

## Dienst einschalten {#service}

::: since 4.0.4060
Der kurze Weg fragt den Zugang für andere Rechner ab und schaltet den Dienst ein:

```
sudo paxon-core --setup-core
```

Antworte auf die Frage nach dem Zugang mit `l` für das lokale Netz, `r` für das Relay oder `b` für beides. Am Ende stehen Schlüssel,
Zugangszeile, QR-Code und die Adresse für den Laptop; dort folgt [Anderen Rechner hinzufügen](page:lan#laptop). Bei aktiver Firewall öffnest
du den genannten Port, siehe [Zugriff aus dem lokalen Netz](page:server#network). Ein weiterer Aufruf ändert den Zugang. Geräte und PaxNet bleiben,
wie sie sind.

Die einzelnen Schritte von Hand:
:::

```
sudo paxon-core --install-service --system
sudo paxon-core --status
```

Der Core läuft sofort und nach jedem Systemstart. Dein Konto wird in die Gruppe `paxon` aufgenommen; nach erneuter Anmeldung ist für
`--status` kein `sudo` mehr nötig.

## Zugriff aus dem lokalen Netz {#network}

1. Öffne die Einstellungen mit `sudo paxon-core --edit` und trag Adresse und Port ein:

    ```toml
    [general]
    listen = "0.0.0.0:7040"
    ```

    `0.0.0.0` steht für alle Netze des Rechners, eine einzelne Adresse nur für deren Netz. Ohne Port gilt 7040, ohne `listen` ist nur dieser
    Rechner zugelassen. Eine Änderung der Zeile übernimmt der laufende Core auch ohne Neustart. Nach dem Speichern prüft `--edit` die Datei
    und startet den Dienst neu.

2. Öffne den Port bei aktiver Firewall: `sudo ufw allow 7040/tcp`.

3. Lass den Laptop zu:

    ```
    sudo paxon-core --system --add-client laptop --qr
    ```

Die Ausgabe enthält den Schlüssel, die Zugangszeile und den QR-Code. Auf dem Laptop folgt
[Anderen Rechner hinzufügen](page:lan#laptop) mit der Adresse des Servers.

## Zugriff über das Relay {#relay}

```
sudo paxon-core --system --relay wss://relay.paxon.app
sudo paxon-core --system --add-client laptop --qr
```

`listen` und eine Portfreigabe sind dafür nicht erforderlich. Der erste Befehl gibt die Relay-Kennung aus; führe ihn vor `--add-client`
aus, damit die Zugangszeile das Relay enthält. `--relay off` schaltet es ab. Zum Datenschutz siehe [Über das Relay](page:relay#privacy).

## Server für andere Programme {#programs}

Die [KISS- und AGWPE-Server](page:other-programs) schaltest du ohne Fenster in der Einstellungsdatei ein:

```toml
[programs.kiss]
on = true
port = 8001
network = true
allowed = ["192.168.1.20"]
```

`[programs.agwpe]` hat dieselben Schlüssel, Vorgabe ist Port 8000. `network` öffnet den Server für andere Rechner, `allowed` beschränkt ihn auf
Adressen oder Netze, `radio` auf einen Funkkanal mit dem Namen aus `--check`, und `sent = true` gibt den Programmen auch gesendete Frames.
`--status` zeigt den Zustand der Server.

## Zugänge verwalten {#clients}

| Befehl | Wirkung |
|---|---|
| `sudo paxon-core --system --clients` | listet Name, Datum der Zulassung und letzte Verbindung |
| `sudo paxon-core --system --remove-client laptop` | sperrt den Schlüssel |
| `sudo paxon-core --system --add-client laptop` | erzeugt einen neuen Schlüssel, der alte wird ungültig |

`--system` bezeichnet die Einstellungen des Dienstes. Ohne diese Option gelten die Befehle für die Einstellungen des angemeldeten
Benutzers.

## Geräte einrichten {#devices}

Rufzeichen und Geräte richtest du vom Laptop aus unter **Extras › Einstellungen** ein. Schnittstellen, Modems und Soundkarten des Servers
listet `paxon-core --list-devices` auf.

Das Konto `paxon` gehört den Gruppen `dialout` (Arch Linux: `uucp`), `audio` und `plugdev` an. Verlangt eine Schnittstelle eine andere
Gruppe, nenne sie in `sudo usermod -aG <gruppe> paxon` und starte den Dienst neu.

## Sicherung {#backup}

```
sudo paxon-core --system --backup /root/paxon.zip --with-keys
```

`--with-keys` nimmt Passwörter und Schlüssel verschlüsselt auf und fragt nach einem Passwort. Zum Einspielen wird der Dienst angehalten.
Dort bezieht sich `--with-keys` nur auf die Schlüssel für andere Rechner und das Relay; lass es weg, wenn der Rechner den gesicherten nicht
ersetzt:

```
sudo systemctl stop paxon-core
sudo paxon-core --system --restore /root/paxon.zip --with-keys
sudo systemctl start paxon-core
```

## Aktualisierung {#update}

```
sudo paxon-core --install-update latest
```

Der Befehl lädt die Pakete der neuesten Version, prüft und installiert sie und startet den Dienst neu. Alternativ
[aktualisiert der Laptop die Gegenseite](page:manage-access#update). Selbsttätig aktualisiert sich der Dienst nicht. Wird das
Paket entfernt, endet er.

::: since 4.0.4061
`paxon-core --self-update` beauftragt den laufenden Dienst mit derselben Aktualisierung und wartet, bis er in der neuen Version läuft. Das
geht ohne `sudo`; es genügt, dass dein Konto der Gruppe `paxon` angehört.
:::

## Protokoll und Zustand {#log}

| Befehl | Ausgabe |
|---|---|
| `paxon-core --status` | Zustand der Geräte, mit `--json` maschinenlesbar; Exit-Code 0 bei fehlerfreiem Betrieb, 1 bei einer Störung, 2 ohne laufenden Core |
| `journalctl -u paxon-core -f` | fortlaufendes Protokoll |
| `sudo paxon-core --check --system` | Prüfung der Einstellungen ohne Änderung |
| `sudo paxon-core --system --diagnosis problem.zip` | Diagnosepaket ohne Passwörter |

Alle Optionen enthält die [Referenz](page:reference#core).

## Andere Systeme {#other-systems}

| System | Einrichtung |
|---|---|
| Linux ohne Paket | `paxon-core` aus dem `tar.gz`; AppImage, nur als Dienst des Benutzers: `./Paxon-<version>-x86_64.AppImage --core --install-service --user` |
| Linux ohne systemd | `paxon-core --service --config <datei>` durch das Init-System; ein [Beispiel für OpenRC](https://github.com/udvlp/Paxon-NT/blob/main/packaging/linux/paxon-core.openrc) liegt dem Quelltext bei |
| macOS | `/Applications/Paxon.app/Contents/MacOS/paxon-core --install-service` |
| Windows | Option »Paxon Core als Dienst einrichten« im Installationsprogramm (unbeaufsichtigt: `/S /SERVICE`); sie legt auch die Firewall-Regel für private Netze und Domänennetze an |

## Fehlersuche {#trouble}

`the core does not start without its settings`
:   `paxon.toml` ist nicht lesbar. Die Zeile davor nennt die Stelle. Berichtige sie mit `sudo paxon-core --edit`; der Dienst versucht den
    Start selbst erneut.

`Permission denied` bei `paxon.toml`
:   `sudo chown paxon:paxon /var/lib/paxon/paxon.toml`

Der Laptop erreicht den Server nicht
:   Das Protokoll enthält nach dem Start »listens for other computers on 0.0.0.0:7040«. Fehlt die Zeile, ist `listen` nicht gesetzt oder der
    Port belegt. Andernfalls sperrt eine Firewall.

Der Laptop meldet einen unbekannten Schlüssel
:   Der Zugang wurde ohne `--system` erteilt und gilt damit nicht für den Dienst.
