Alle Tasten auf einen Blick, danach die [Ordner und Dateien](page:reference#files) von Paxon und seine
[Optionen](page:reference#command-line) auf der Befehlszeile. Am Mac wirkt `Cmd` wie `Strg`.

## Kanäle {#channels}

| Taste | Wirkung |
|---|---|
| `F1` bis `F10` | Kanal 1 bis 10 |
| `Umschalt` und `F1` bis `F10` | Kanal 11 bis 20 |
| `Strg` und `F1` bis `F10` | Kanal 21 bis 30 |
| `F12` | Monitor und gehörte Stationen |
| `Esc` | Befehlszeile: `c DB0XYZ` verbindet, `d` trennt |

## Schreiben {#input}

| Taste | Wirkung |
|---|---|
| `Enter` | sendet die Zeile, in der der Cursor steht |
| `Strg` und `Enter` | neue Zeile, ohne zu senden |
| `Strg`, `Umschalt` und `Enter` | sendet die Zeile ohne Zeilenende |
| `Strg` und `1` bis `9` | sendet den Textbaustein 1 bis 9 |
| `Strg`, `Umschalt` und `1` bis `0` | setzt den Textbaustein 1 bis 10 in den Eingabebereich |

## Lesen {#output}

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
| `Strg` und `0` | Schrift wie eingestellt |
| `Strg` und `E` | lokales Echo an oder aus |
| `Strg` und `H` | zeigt, was Paxon über die Verbindung weiß |

## Listen in der Mailbox {#mailbox}

| Taste | Wirkung |
|---|---|
| `F11` | zur letzten Liste, noch einmal: zurück ans Ende |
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

Unterstrichene Buchstaben erreichst du mit `Alt`: `Alt` und `D` öffnet zum Beispiel das Menü **Datei**. Unter macOS gibt es
das nicht.

## Ordner und Dateien {#files}

Paxon hält alles, was du einstellst, in einem Ordner:

| System | Ordner |
|---|---|
| Linux | `~/.config/paxon` |
| Windows | `%APPDATA%\Paxon` |
| macOS | `~/Library/Application Support/Paxon` |

| Datei oder Ordner darin | Inhalt |
|---|---|
| `paxon.toml` | Rufzeichen, Geräte, Kanäle, Texte und alles, was nicht zum Fenster gehört |
| `client.toml` | Aussehen, Klänge, Benachrichtigungen |
| `state.toml`, `client.state.toml` | gemerkte Verbindungen, Fensterpositionen, zuletzt benutzte Einträge |
| `paxon.toml.bak` | die Einstellungen vor einer Umstellung oder einem Import |
| `Database` | die Stationsdatenbank |
| `Station Keys` | die öffentlichen PGP-Schlüssel der Stationen |
| `Sound` | die Klänge |
| `Text Buffers` | der Text der Konsolen und die angefangenen Eingabezeilen |
| `Incomplete Files` | angefangene Dateien, die sich fortsetzen lassen |
| `Backups` | was vor dem Einspielen einer [Sicherung](page:backup) da war |
| `paxon.log`, `paxon-core.log` | die Protokolle, mit `.old` am Ende das ältere |

Empfangene Dateien liegen nicht hier, sondern im Ordner für [empfangene Dateien](page:receive-files). Beende Paxon, bevor du an
diesen Dateien etwas änderst.

::: warning
In diesem Ordner stehen auch deine Passwörter und Schlüssel. Gib ihn nicht weiter. Zum Melden eines Fehlers ist das
[Diagnosepaket](page:backup#diagnosis) da.
:::

## Paxon mit Optionen starten {#command-line}

`paxon` versteht auf der Befehlszeile:

| Option | Wirkung |
|---|---|
| `--config test.toml` | nimmt diese Einstellungsdatei statt der gewöhnlichen, zum Beispiel für ein zweites Rufzeichen |
| `--lang EN` | startet in dieser Sprache: `DE`, `EN`, `FR`, `ES`, `IT`, `PT` oder `NL` |
| `--import-registry` | übernimmt die Einstellungen von [Paxon 3](page:from-paxon3) noch einmal |
| `--import-reg alt.reg` | übernimmt sie aus einer Datei, die der Registrierungs-Editor exportiert hat |
| `--version` | nennt die Version und endet |

Jede Einstellungsdatei hat ihre eigenen Dateien daneben; mit verschiedenen kann Paxon zweimal zugleich laufen. Am Mac steht das
Programm in `Paxon.app/Contents/MacOS`.

## Paxon ohne Fenster {#core}

`paxon-core` ist der Teil von Paxon, der Geräte und Verbindungen bedient. Das Fenster startet ihn von selbst. Von Hand brauchst
du ihn nur für einen Rechner ohne Bildschirm:

| Option | Wirkung |
|---|---|
| `--config DATEI` | nimmt diese Einstellungsdatei |
| `--listen ADRESSE` | nimmt dort Fenster von anderen Rechnern an, ohne Angabe auf dem Port 7040 |
| `--foreground` | zeigt das Protokoll auch auf der Konsole |
| `--install-service`, `--uninstall-service` | richtet den Core als Dienst ein, der mit dem Rechner startet, oder entfernt ihn |
| `--service-status` | sagt, ob der Dienst eingerichtet ist und läuft |
| `--system`, `--user` | meint den Dienst des Rechners oder deinen eigenen |
| `--take-data DATEI` | übergibt dem Dienst des Rechners die Daten dieser Einstellungen |
| `--setup-paxnet` | richtet PaxNet mit Fragen ein |
| `--edit` | öffnet die Einstellungen in einem Editor und prüft sie, bevor sie gelten |
| `--check` | prüft die Einstellungen, ändert nichts |
| `--list-devices` | nennt serielle Schnittstellen, Modems und Soundkarten |
| `--status` | sagt, wie es dem laufenden Core geht; mit `--json` für Programme |
| `--node RUFZEICHEN` | öffnet den Prompt von PaxNet als Sysop |
| `--add-client NAME` | macht einen Schlüssel für einen anderen Rechner; mit `--qr` auch als QR-Code |
| `--remove-client NAME`, `--clients` | nimmt einen Schlüssel zurück, zählt sie auf |
| `--relay URL` | stellt das Relay ein, über das der Core erreichbar ist; `off` schaltet es ab |
| `--backup DATEI` | sichert; mit `--with-texts` auch die Texte, mit `--with-keys` auch Passwörter und Schlüssel |
| `--restore DATEI` | spielt eine Sicherung ein |
| `--diagnosis DATEI` | schreibt ein Diagnosepaket |
| `--install-update VERSION` | installiert unter Linux diese Version, `latest` die neueste |
| `--version`, `--help` | nennt die Version oder alle Optionen |

Für einen ganzen Rechner ohne Bildschirm gibt es eine
[eigene Anleitung](https://github.com/udvlp/Paxon-NT/blob/main/PAXNET.de.md).
