Tastenbelegung, [Ordner und Dateien](page:reference#files) und [Befehlszeilenoptionen](page:reference#command-line). Unter macOS
entspricht `Cmd` der Taste `Strg`.

## Kanäle {#channels}

| Taste | Wirkung |
|---|---|
| `F1` bis `F10` | Kanal 1 bis 10 |
| `Umschalt` und `F1` bis `F10` | Kanal 11 bis 20 |
| `Strg` und `F1` bis `F10` | Kanal 21 bis 30 |
| `F12` | Monitor und gehörte Stationen |
| `Esc` | Befehlszeile: `c DB0XYZ` verbindet, `d` trennt |

## Eingabebereich {#input}

| Taste | Wirkung |
|---|---|
| `Enter` | sendet die Zeile, in der der Cursor steht |
| `Strg` und `Enter` | neue Zeile, ohne zu senden |
| `Strg`, `Umschalt` und `Enter` | sendet die Zeile ohne abschließendes CR |
| `Strg` und `1` bis `9` | sendet den Textbaustein 1 bis 9 |
| `Strg`, `Umschalt` und `1` bis `0` | fügt den Textbaustein 1 bis 10 in den Eingabebereich ein |

## Konsole {#output}

| Taste | Wirkung |
|---|---|
| `Tab` | von der Konsole in den Eingabebereich |
| `Umschalt` und `Tab` | vom Eingabebereich in die Konsole |
| `Bild auf`, `Bild ab` | eine Seite zurück oder vor |
| `Strg` und `Bild auf`, `Bild ab` | eine Zeile zurück oder vor |
| `Strg` und `Pos1`, `Ende` | an den Anfang oder ans Ende |
| `Strg` und `F` | suchen |
| `Strg` und `G` | weitersuchen |
| `Strg` und `+`, `-` | Schrift größer oder kleiner |
| `Strg` und `0` | eingestellte Schriftgröße |
| `Strg` und `E` | lokales Echo an oder aus |
| `Strg` und `H` | zeigt Angaben zur Verbindung |

## Mailboxlisten {#mailbox}

| Taste | Wirkung |
|---|---|
| `F11` | zur letzten Liste, erneut: ans Ende |
| `R` oder Leertaste | Nachricht zum Lesen markieren |
| `E` | Nachricht zum Löschen markieren |
| `Enter` | Befehle für die Markierungen absenden |
| `Strg` und `Pfeil auf`, `Pfeil ab` | Liste davor oder danach |

## Text bearbeiten {#edit}

| Taste | Wirkung |
|---|---|
| `Strg` und `C` | kopieren |
| `Strg` und `X` | ausschneiden |
| `Strg` und `V` | einfügen |
| `Strg` und `A` | alles markieren |

## In den Dialogen {#dialogs}

| Taste | Wo | Wirkung |
|---|---|---|
| `F1` bis `F12` | **Verbinden** | wählt den Funkkanal |
| `Strg` und `Pfeil auf`, `Pfeil ab` | Geräteliste | verschiebt das Gerät |
| `Einfg`, `Entf` | Stationsliste | fügt eine Station hinzu oder entfernt sie |
| `Enter` | gehörte Stationen | öffnet **Verbinden** mit der Station |

::: since 4.0.4058
`F1` öffnet im Browser die Handbuchseite zum Dialog oder zu seiner gerade gezeigten Seite, **Info › Handbuch** das Inhaltsverzeichnis. In
**Verbinden** und **Senden** wählt `F1` wie im Hauptfenster einen Kanal.
:::

Unterstrichene Buchstaben sind Zugriffstasten: `Alt` und `D` öffnet das Menü **Datei**. Unter macOS gibt es sie nicht.

::: since 4.0.4064
Die Spalten einer Liste lassen sich am Spaltenkopf mit der Maus an eine andere Stelle ziehen, ihre Breite ändert die Trennlinie
zwischen den Köpfen. Die Reihenfolge merkt sich Paxon.
:::

## Experimente {#experiments}

**Extras › Einstellungen › Erweitert › Experimente** schaltet Funktionen frei, die noch erprobt werden. Sie können sich ändern oder wieder
entfallen. Ein Experiment gilt für den Core und damit für alle seine Fenster.

Der Dialog nennt zu jedem Experiment, was es bewirkt. Ist ein Schalter grau, enthält der verbundene Core das Experiment nicht; der Text
darunter sagt, auf welchem Rechner er läuft. Wird ein Experiment abgeschaltet, entfernt **Übernehmen** auch, was damit eingerichtet wurde.

## Ordner und Dateien {#files}

Einstellungen und Daten liegen in einem Ordner:

| System | Ordner |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

| Datei oder Ordner | Inhalt |
|---|---|
| `paxon.toml` | Rufzeichen, Geräte, Kanäle, Texte, Ordner, Experimente |
| `client.toml` | Aussehen, Klänge, Benachrichtigungen, Startbild, Suche nach neuen Versionen |
| `state.toml`, `client.state.toml` | gespeicherte Verbindungen, Fensterpositionen, zuletzt benutzte Einträge |
| `paxon.toml.bak` | Einstellungen vor einer Umstellung oder einem Import |
| `paxon.toml.broken` | nicht lesbare Einstellungen; Paxon beginnt dann mit den Vorgaben |
| `paxon-cores.toml` | andere Rechner, auf denen dieses Paxon arbeitet, mit ihren Schlüsseln |
| `paxon-clients.toml`, `paxon-relay.key` | Schlüssel der zugelassenen Rechner, Schlüssel für das Relay |
| `paxon-mailbox` | Nachrichten und Benutzer der [Mailbox von PaxNet](page:paxnet-mailbox) |
| `paxon-paxnet.state` | Verbindungen von PaxNet zwischen Ende und nächstem Start |
| `paxon-ax25.toml` | Stationen, die `SABME` nicht kennen; Paxon verbindet zu ihnen 30 Tage lang gleich mit `SABM` |
| `paxon-convers.toml` | was Besucher im [Convers](page:convers) eingestellt haben: `/personal`, Breite, Zeichensatz |
| `paxon-axudp-10093.state` | Stationen des [AXUDP-Userzugangs](page:axudp-users) mit ihren Adressen; statt 10093 dessen UDP-Port |
| `Database` | Stationsdatenbank |
| `Station Keys` | öffentliche PGP-Schlüssel der Stationen |
| `Sound` | Klänge |
| `Text Buffers` | Text der Konsolen und Inhalt der Eingabebereiche |
| `Incomplete Files` | unvollständige Dateien für die Wiederaufnahme |
| `Backups` | Stand vor dem Einspielen einer [Sicherung](page:backup) |
| `paxon.log`, `paxon-core.log` | Protokolle, mit der Endung `.old` das vorige |

Empfangene Dateien liegen im [Empfangsordner](page:receive-files#folder). Beende Paxon, bevor du Dateien von Hand änderst.

::: warning
Der Ordner enthält Passwörter und Schlüssel im Klartext. Gib für Fehlermeldungen nur das
[Diagnosepaket](page:backup#diagnosis) weiter.
:::

## Befehlszeile {#command-line}

Optionen von `paxon`:

| Option | Wirkung |
|---|---|
| `--config test.toml` | verwendet diese Einstellungsdatei, zum Beispiel für ein zweites Rufzeichen |
| `--lang EN` | startet in dieser Sprache: `DE`, `EN`, `FR`, `ES`, `IT`, `PT` oder `NL` |
| `--import-registry` | importiert die Einstellungen von [Paxon 3](page:from-paxon3) erneut |
| `--import-reg alt.reg` | importiert sie aus einem Export des Registrierungs-Editors |
| `--version` | gibt die Version aus |

Zu jeder Einstellungsdatei gehören eigene Begleitdateien, bei `test.toml` also `test.client.toml`, `test.state.toml` und
`test.client.state.toml`. Mit verschiedenen Einstellungsdateien in getrennten Ordnern kann Paxon
mehrfach laufen. Unter macOS liegt das Programm in `Paxon.app/Contents/MacOS`.

## Paxon ohne Fenster {#core}

`paxon-core` bedient Geräte und Verbindungen und wird normalerweise vom Fenster gestartet. Der direkte Aufruf ist für Rechner ohne
grafische Oberfläche gedacht:

| Option | Wirkung |
|---|---|
| `--config DATEI` | verwendet diese Einstellungsdatei |
| `--listen ADRESSE` | nimmt unter dieser Adresse Verbindungen von Fenstern auf anderen Rechnern an, Vorgabe Port 7040 |
| `--foreground` | gibt das Protokoll zusätzlich im Terminal aus |
| `--install-service`, `--uninstall-service` | installiert oder entfernt den Core als Dienst |
| `--service-status` | zeigt den Zustand des Dienstes |
| `--system`, `--user` | wählt den systemweiten Dienst oder den des Benutzers |
| `--take-data DATEI` | übergibt dem systemweiten Dienst die Daten dieser Einstellungen |
| `--replace-data` | ersetzt dabei vorhandene Daten des Dienstes; sie bleiben im Unterordner `before <Datum>` |
| `--setup-paxnet` | richtet PaxNet im Dialog ein |
| `--edit` | öffnet die Einstellungen in einem Editor und prüft sie vor der Übernahme |
| `--check` | prüft die Einstellungen ohne Änderung |
| `--list-devices` | listet serielle Schnittstellen, Modems und Soundkarten |
| `--status` | zeigt den Zustand des laufenden Core; mit `--json` maschinenlesbar |
| `--node RUFZEICHEN` | öffnet den Prompt von PaxNet als Sysop |
| `--add-client NAME` | erzeugt einen Schlüssel für einen anderen Rechner; mit `--qr` auch als QR-Code |
| `--remove-client NAME`, `--clients` | widerruft einen Schlüssel, listet alle auf |
| `--relay URL` | stellt das Relay ein, über das der Core erreichbar ist; `off` schaltet es ab |
| `--backup DATEI` | erstellt eine Sicherung; mit `--with-texts` einschließlich der Texte, mit `--with-keys` der Passwörter und Schlüssel |
| `--restore DATEI` | spielt eine Sicherung ein; mit `--with-keys` auch die Schlüssel für andere Rechner und das Relay, nur wenn dieser Rechner den gesicherten ersetzt |
| `--diagnosis DATEI` | schreibt ein Diagnosepaket |
| `--install-update VERSION` | installiert unter Linux diese Version oder mit `latest` die neueste |
| `--version`, `--help` | gibt Version oder Hilfe aus |

::: since 4.0.4069
`--without-mail` lässt bei `--backup` die Nachrichten der Mailbox von PaxNet weg und bei `--restore` die vorhandenen unverändert.
:::

::: since 4.0.4060
`--setup-core` fragt den Zugang für andere Rechner ab, im eigenen Netz oder über ein Relay, und richtet den Dienst ein, siehe
[Server und Raspberry Pi](page:server#service). Es bearbeitet dieselben Einstellungen wie `--setup-paxnet`.
:::

::: since 4.0.4061
`--self-update` installiert die neueste Version über den laufenden Core, als systemweiter Dienst ohne Administratorrechte, siehe
[Aktualisierung](page:server#update). Läuft kein Core, ersetzt es ein AppImage oder die macOS-App selbst, startet unter Windows das
Installationsprogramm und verlangt bei den Linux-Paketen `sudo`. ZIP und `tar.gz` aktualisiert es nicht.
:::

::: since 4.0.4066
`--check --ports` prüft die Geräte des laufenden Core, ohne zu senden, und nennt je Punkt die Abhilfe, siehe [Prüfen](page:devices#check).
Die Ausgabe ist englisch, die Exit-Codes sind die von `--status`: 0 ohne Fehler, 1 mit Fehler, 2 ohne laufenden Core.
:::

::: since 4.0.4071
`paxon-core --api` und `--mcp` verbinden Skripte und KI-Agenten mit dem laufenden Core, `--files ORDNER` gibt ihnen einen Ordner für Dateien
frei, `--access DATEI` führt mit der Zugangszeile in dieser Datei zum Core eines anderen Rechners, siehe
[Skripte und KI-Agenten](page:scripts).
:::

`--status` und `--node` nehmen den laufenden Core des Benutzers, sonst den des systemweiten Dienstes, und starten keinen. `--setup-paxnet` und
`--edit` bearbeiten die Einstellungen des systemweiten Dienstes (macOS: des Benutzers), alle anderen ohne `--system` die des Benutzers.
`--listen` gilt für diesen Lauf anstelle von `listen` in der Einstellungsdatei, zusammen mit `--install-service` dauerhaft.
`--install-service --system` startet einen bereits laufenden Dienst neu.

Die Linux-Pakete enthalten eine Handbuchseite: `man paxon-core`.

Die Einrichtung eines Rechners ohne grafische Oberfläche beschreiben [Server und Raspberry Pi](page:server) und
[PaxNet ohne Desktop](page:paxnet-headless).
