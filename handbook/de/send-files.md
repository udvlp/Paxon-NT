**Datei › Senden** überträgt Dateien und Texte auf dem gewählten Kanal, mit einem der üblichen Binärprotokolle oder als reiner
Text.

## Ablauf {#steps}

1. Wähle den verbundenen Kanal und dann **Datei › Senden**.
2. Wähle links **Datei(en)** und rechts das Protokoll, dann **Weiter**.
3. Stell mit **Hinzufügen** die Dateien zusammen. Darunter stehen Größe und, soweit bekannt, die geschätzte
   Dauer: nach der letzten Übertragung auf dieser Verbindung, sonst nach der Datenrate des Funkkanals (Soundmodem, AATiS-Modems).
4. Klicke auf **Fertigstellen**; weitere Schritte sind optional.

![Der Senden-Dialog mit der Wahl des Protokolls](scene:send)

Mehrere Dateien werden nacheinander übertragen. Den Fortschritt zeigt die [Statuszeile](page:receive-files#progress), wartende
Dateien die **Warteschlange** im selben Dialog. **Abbrechen** in der Befehlsleiste beendet die laufende Übertragung.

Dateien lassen sich auch aus dem Dateimanager auf die Konsole, einen Kanal der Leiste oder den Senden-Dialog ziehen.

## Protokolle {#protocol}

Beide Seiten müssen das Protokoll beherrschen:

| Protokoll | Merkmale | Verbreitung |
|---|---|---|
| **Didadit** | Prüfsumme je Block, Wiederaufnahme nach Abbruch | Paxon und andere neuere Terminals |
| **YAPP** | Prüfsummen (YappC) und Wiederaufnahme, wenn die Gegenseite sie unterstützt | BPQMail und viele Programme außerhalb Deutschlands |
| **AutoBin** | Prüfsumme am Ende, keine Wiederaufnahme | fast alle deutschen Terminals, DieBox, OpenBCM |
| **7Plus** | Textkodierung mit Fehlerkorrektur für Nachrichten, siehe [7Plus](page:seven-plus) | Mailboxen |
| **GoText** | Text, der beim Empfänger als Datei gespeichert wird | einige Terminals |
| **Text** | ohne Protokoll | jede Gegenstation |

## Bilder verkleinern {#picture}

Bei 1200 Bit/s liegt der Durchsatz im besten Fall bei gut 100 Byte/s; ein Foto von 3 MB bräuchte über sieben Stunden.
**Bild verkleinern** rechnet das gewählte Bild vor dem Senden um. **Längere Kante** und **Qualität** bestimmen das Ergebnis,
Vorschau und Übertragungsdauer werden mitgeführt.

![Ein Foto wird vor dem Senden verkleinert](scene:shrink-picture)

Die Originaldatei bleibt unverändert. **Bild einfügen** übernimmt ein Bild aus der Zwischenablage.

## ZIP und Teilen {#zip}

**Als ZIP senden, wenn es dadurch kleiner wird** komprimiert jede Datei, bei der es lohnt. Die Gegenstation muss sie entpacken.

**Teilen** im folgenden Schritt zerlegt große Dateien, zum Beispiel in Teile zu 10 kB (Format BinSplit). Nach einem Abbruch sind dann nur die
fehlenden Teile zu wiederholen. Paxon setzt solche Teile beim Empfang selbst zusammen.

## Texte senden {#text}

1. Wähle im ersten Schritt **Texteingabe** statt **Datei(en)**.
2. Gib den Text ein oder füg ihn ein.
3. Für eine Nachricht an eine Mailbox trägst du im nächsten Schritt unter **Text vorher** den Befehl ein, etwa
   `s dl2abc Hallo`, und unter **Text nachher** die Endekennung `^Z`.
4. Klicke auf **Fertigstellen**.

Beide Texte lassen sich als **Vorlagen** speichern. Darin steht `%n` für den Dateinamen, `%p` für die Nummer des Teils und `%q`
für die Anzahl der Teile.

Texte können im letzten Schritt [mit PGP signiert](page:pgp#sign) werden.

## Fehlersuche {#trouble}

Die Übertragung beginnt nicht
:   Die Gegenseite kennt das Protokoll nicht oder hat den automatischen Empfang ausgeschaltet.

**Fertigstellen** ist grau
:   Der Kanal ist nicht verbunden, oder es ist keine Datei gewählt.
