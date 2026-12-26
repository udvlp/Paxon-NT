Oben die Konsole zum Lesen, darunter der Eingabebereich zum Schreiben. Hier steht, was die beiden können, das man nicht
auf den ersten Blick sieht.

## Schreiben {#input}

`Enter` sendet die Zeile, in der der Cursor steht. Gesendete Zeilen bleiben im Eingabebereich stehen; geh hin und drück
noch einmal `Enter`, dann gehen sie wieder hinaus. So wiederholst du einen langen Befehl.

- `Strg` und `Enter` macht eine neue Zeile, ohne zu senden. Damit bereitest du einen Text vor.
- `Strg`, `Umschalt` und `Enter` sendet die Zeile ohne Zeilenende. Das brauchst du selten, etwa für die Eingabe eines
  einzelnen Zeichens.
- `^` und ein Buchstabe sendet ein Steuerzeichen: `^Z` ist das Zeichen `Strg` und `Z`, mit dem viele Mailboxen eine
  Nachricht beenden.

Markierst du mehrere Zeilen und fügst sie aus der Zwischenablage ein, sendet Paxon nichts, bis du `Enter` drückst.

## Zurücklesen {#scroll}

Das Mausrad, der Rollbalken und `Bild auf` blättern in der Konsole zurück. Kommt inzwischen neuer Text, bleibt die Anzeige
stehen, wo du liest. `F11` bringt dich ans Ende und zurück zum Eingabebereich.

`Tab` wechselt von der Konsole in den Eingabebereich, `Umschalt` und `Tab` zurück.

![Konsole, Eingabebereich und Monitor](scene:main-connected)

## Suchen und kopieren {#find}

**Bearbeiten › Suchen** oder `Strg` und `F` sucht in dem Bereich, in dem du gerade bist. `Strg` und `G` springt zum nächsten
Treffer.

Text markierst du mit gedrückter Maustaste, `Strg` und `C` kopiert ihn. **Bearbeiten › Ausgabefenster löschen** leert die
Konsole des Kanals; Paxon fragt vorher.

## In eine Datei mitschreiben {#save}

**Datei › Speichern** schreibt ab jetzt alles, was in der Konsole dieses Kanals erscheint, in eine Datei. In der Statuszeile
steht ihr Name. Ein zweiter Klick auf **Speichern** beendet das Mitschreiben. Gibt es die Datei schon, kannst du sie ersetzen
oder anhängen.

Steht der Text schon da, markier ihn zuerst: **Speichern** schreibt dann nur diese Stelle in die Datei.

## Textbausteine {#macros}

Zehn kurze Texte liegen auf Tasten, zum Beispiel deine Standortangaben oder ein Gruß.

1. Wähle unter **Extras › Einstellungen › Texte** oben »Textbaustein 1 (Strg+1)« und schreib deinen Text.
2. Drück auf einem verbundenen Kanal `Strg` und `1`: Der Text geht sofort hinaus.
3. Mit `Strg`, `Umschalt` und `1` kommt er nur in den Eingabebereich, und du kannst ihn noch ändern.

Den zehnten Baustein gibt es nur auf dem zweiten Weg, mit `Strg`, `Umschalt` und `0`: `Strg` und `0` stellt die
Schriftgröße zurück.

## Lokales Echo {#echo}

Normal steht in der Konsole auch, was du selbst schreibst, in Rot. Manche Gegenstationen schicken alles zurück, dann siehst
du es doppelt. Schalt dafür **Verbindung › Lokales Echo** aus, es gilt nur für diesen Kanal.

## Uhrzeit an den Zeilen {#timestamp}

Mit **Zeitstempel** unter **Extras › Einstellungen › Allgemein** steht vor dem Text, wann er kam. Auch ohne den Haken weiß
Paxon es: Halte die Maus auf den Rand links neben einer Zeile.

## Umlaute {#charset}

Beim Lesen erkennt Paxon selbst, wie Umlaute geschrieben sind. Beim Senden nimmt es die ältere Schreibweise, die fast alle
Mailboxen verstehen. Sieht die Gegenstation bei dir Zeichensalat, wähl **Verbindung › Zeichensatz**:

| Auswahl | Wofür |
|---|---|
| **Latin-1** | ab Werk; ältere Mailboxen und Terminals |
| **UTF-8** | neue Programme und Linux |
| **Automatisch** | UTF-8, sobald die Gegenstation es selbst benutzt |

## Größer und kleiner {#zoom}

`Strg` und `+` vergrößert die Schrift in Konsole, Eingabebereich und Monitor, `Strg` und `-` verkleinert sie, `Strg` und
`0` stellt sie zurück. Schriftart und Farben stehen unter [Aussehen und Klänge](page:look-sound).
