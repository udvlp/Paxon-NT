Paxon erkennt den Beginn einer Übertragung am Protokollkopf und speichert die Datei im Empfangsordner.

## Fortschritt {#progress}

Die Statuszeile zeigt Fortschrittsbalken, Dateiname und Größe:

![Eine Datei kommt an: 42 Prozent](scene:transfer#marks)

Der Balken (1) gehört zum gewählten Kanal; Übertragungen auf anderen Kanälen laufen unabhängig davon weiter. Nach dem Ende spielt
Paxon einen Klang und nennt den Speicherort in der Konsole. **Abbrechen** in der Befehlsleiste beendet den Empfang.

## Empfangsordner {#folder}

Der Ordner steht unter **Extras › Einstellungen › Dateien** bei **Empfang**; vorgegeben ist der Ordner für Downloads. Vorhandene Dateien
werden nicht überschrieben; eine gleichnamige heißt zum Beispiel `Antenne (1).jpg`.

## Automatischer Empfang {#automatic}

Erkannt werden Didadit, YAPP, AutoBin, 7Plus und GoText. Auf derselben Seite ist festgelegt, wann der Empfang startet:

| Einstellung | Bedeutung |
|---|---|
| **immer** | bei jeder Station |
| **nicht bei Box/Digi** | nur bei Terminals, nicht bei Mailboxen und Digipeatern |
| **nie** | der Empfang startet nicht |

Maßgeblich ist der Stationstyp, den Paxon erkennt oder den du in der [Stationsdatenbank](page:stations#general) festlegst.

## Wiederaufnahme nach Abbruch {#resume}

Unvollständige Dateien aus Didadit und YAPP bleiben 30 Tage gespeichert. Wird dieselbe Datei erneut gesendet, setzt die
Übertragung an der Abbruchstelle fort; bei YAPP muss die Gegenseite das unterstützen. AutoBin beginnt immer von vorn.

## Geteilte Dateien {#parts}

Paxon setzt geteilte Dateien zusammen, sobald alle Teile vorliegen. Für 7Plus gilt dasselbe, einschließlich der
[Fehlerkorrektur](page:seven-plus#damaged).

## Fehlersuche {#trouble}

In der Konsole erscheinen Binärdaten
:   Der Empfang wurde nicht gestartet. Prüfe **Automatischer Empfang** und den Stationstyp, und lass die Datei erneut senden.

Die Übertragung stockt
:   Prüfe die Strecke im [Monitor](page:monitor) oder im [Link-Inspektor](page:ax25#inspector). Häufige `REJ` und wiederholte
    I-Frames weisen auf Übertragungsfehler oder Kollisionen hin.

::: warning
Die Prüfsummen sichern die Übertragung, nicht den Inhalt. Öffne Programme und Dokumente nur aus vertrauenswürdiger Quelle.
:::
