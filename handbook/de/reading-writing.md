Funktionen von Konsole und Eingabebereich, Mitschnitt, Textbausteine und Zeichensätze.

## Senden {#input}

`Enter` sendet die Zeile, in der der Cursor steht. Gesendete Zeilen bleiben im Eingabebereich und lassen sich erneut absenden.

- `Strg` und `Enter`: neue Zeile, ohne zu senden.
- `Strg`, `Umschalt` und `Enter`: Zeile ohne abschließendes CR senden.
- `^` und ein Buchstabe: Steuerzeichen, zum Beispiel `^Z` (0x1A) als Endekennung einer Nachricht in vielen Mailboxen.

Aus der Zwischenablage eingefügte Zeilen werden erst mit `Enter` gesendet.

## Zurückblättern {#scroll}

Mausrad, Rollbalken und `Bild auf` blättern in der Konsole. Neuer Text verschiebt die Ansicht dabei nicht. `F11` springt ans Ende
und in den Eingabebereich; `Tab` und `Umschalt` und `Tab` wechseln zwischen den Bereichen.

![Konsole, Eingabebereich und Monitor](scene:main-connected)

## Suchen und Kopieren {#find}

**Bearbeiten › Suchen** (`Strg` und `F`) durchsucht den aktiven Bereich, `Strg` und `G` springt zum nächsten Treffer. Markierter
Text wird mit `Strg` und `C` kopiert. **Bearbeiten › Ausgabefenster löschen** leert die Konsole des Kanals nach Rückfrage.

## Mitschnitt in eine Datei {#save}

**Datei › Speichern** schreibt ab diesem Zeitpunkt den gesamten Text des Kanals in eine Datei, bis **Speichern** erneut gewählt
wird. Die Statuszeile zeigt den Dateinamen. An eine vorhandene Datei kann angehängt werden.

Ist Text markiert, speichert der Befehl nur die Markierung.

## Textbausteine {#macros}

Zehn Texte lassen sich auf Tasten legen, unter **Extras › Einstellungen › Texte** ab »Textbaustein 1 (Strg+1)«.

1. `Strg` und `1` bis `9` sendet den Baustein sofort.
2. `Strg`, `Umschalt` und `1` bis `0` fügt ihn in den Eingabebereich ein.

Der zehnte Baustein ist nur auf dem zweiten Weg erreichbar, da `Strg` und `0` die Schriftgröße zurückstellt.

## Lokales Echo {#echo}

Paxon zeigt gesendeten Text selbst an. Sendet die Gegenstation ein Echo, schalte **Verbindung › Lokales Echo** für diesen Kanal
aus.

## Zeitstempel {#timestamp}

**Zeitstempel** unter **Extras › Einstellungen › Allgemein** stellt dem Text die Empfangszeit voran. Unabhängig davon zeigt sie
der Tooltip am linken Rand der Zeile.

## Zeichensatz {#charset}

Beim Empfang erkennt Paxon die Kodierung selbst. Für die Senderichtung gilt **Verbindung › Zeichensatz**, je Verbindung:

| Auswahl | Anwendung |
|---|---|
| **Latin-1** | Vorgabe; ältere Mailboxen und Terminals (Windows-1252) |
| **UTF-8** | aktuelle Software |
| **Automatisch** | UTF-8, sobald die Gegenstation es verwendet |

## Schriftgröße {#zoom}

`Strg` und `+` oder `-` ändert die Schriftgröße in Konsole, Eingabebereich und Monitor, `Strg` und `0` stellt sie zurück.
Schriftart und Farben stehen unter [Aussehen, Klänge, Hinweise](page:look-sound).
