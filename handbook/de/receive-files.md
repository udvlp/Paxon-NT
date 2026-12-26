Zum Empfangen musst du nichts tun: Beginnt die Gegenstation eine Übertragung, erkennt Paxon das Protokoll und legt die Datei
in deinen Ordner für Downloads.

## Der Fortschritt {#progress}

Links in der Statuszeile läuft ein gelber Balken, daneben stehen Name und Größe der Datei:

![Eine Datei kommt an: 42 Prozent](scene:transfer#marks)

Der Balken (1) zeigt den gewählten Kanal. Auf anderen Kanälen laufen Übertragungen weiter, während du woanders liest. Ist
die Datei da, spielt Paxon einen Klang und nennt in der Konsole ihren Ort. **Abbrechen** in der Befehlsleiste beendet den
Empfang.

## Wohin mit den Dateien? {#folder}

Unter **Extras › Einstellungen › Dateien** steht bei **Empfang** der Ordner. Gibt es eine Datei dieses Namens schon, heißt die
neue zum Beispiel `Antenne (1).jpg`; überschrieben wird nie.

## Was von selbst startet {#automatic}

Paxon erkennt Didadit, YAPP, AutoBin, 7Plus und GoText an ihrer ersten Zeile. Auf derselben Seite bestimmst du, ob der Empfang
dann beginnt:

| Einstellung | Bedeutung |
|---|---|
| **immer** | bei jeder Station |
| **nicht bei Box/Digi** | nur bei Terminals; bei Mailboxen und Digipeatern bleibt es Text |
| **nie** | Paxon zeigt nur an, was kommt |

Was für eine Station das ist, erkennt Paxon selbst; feststellen kannst du es in der [Stationsdatenbank](page:stations).

## Nach einem Abbruch weitermachen {#resume}

Reißt eine Übertragung mit Didadit oder YAPP ab, behält Paxon den Anfang 30 Tage lang. Lass dir dieselbe Datei noch einmal
schicken, dann geht es an der Stelle weiter. Bei YAPP muss die Gegenseite das ebenfalls können. AutoBin beginnt immer von
vorn.

## Dateien in Teilen {#parts}

Kommt eine Datei in Teilen, setzt Paxon sie zusammen, sobald der letzte da ist. Fehlt einer, bleiben die anderen liegen und
warten. Für 7Plus gilt dasselbe, dazu gehört ein bisschen mehr: [7Plus](page:seven-plus).

## Es klappt nicht? {#trouble}

Statt einer Datei stehen seltsame Zeichen in der Konsole
:   Der Empfang ist nicht gestartet. Sieh nach, ob er unter **Automatischer Empfang** eingeschaltet ist, und lass die Datei
    noch einmal senden.

Die Gegenseite sendet, aber bei dir bewegt sich nichts
:   Sieh in den Monitor. Kommen dort blaue Zeilen, dauert es nur; gibt es viele mit `REJ`, ist die Funkstrecke schlecht.

::: warning
Öffne Programme und Dokumente nur, wenn du dem Absender vertraust. Paxon prüft, ob eine Datei heil angekommen ist, nicht, ob
sie harmlos ist.
:::
