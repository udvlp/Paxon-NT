Eine *Bake* ist ein kurzer Text an alle, ohne Verbindung. Damit zeigst du, dass es dich gibt, oder als APRS-Position, wo du
bist.

## Eine Bake senden {#text}

1. Wähle **Verbindung › Bake**.
2. Wähle bei **Kanal**, worüber sie gehen soll, und dein Rufzeichen.
3. Lass die Auswahl auf **Text** und schreib eine kurze Zeile.
4. Klicke auf **Senden**. Das geht einmal hinaus.

Bei **Ziel und Digipeater** steht `BEACON`; `CQ` ist ebenso üblich. Digipeater schreibst du dahinter, wie beim
[Verbinden](page:connecting#path).

## Die Position für APRS {#aprs}

APRS-Stationen zeigen einander auf der Karte. Sie arbeiten in Europa meist auf 144,800 MHz mit 1200 Bit/s.

![Eine Bake als APRS-Position](scene:beacon)

1. Wähle **APRS-Position**.
2. Trag bei **Position** deinen Locator ein, zum Beispiel `JO40IC`, oder Koordinaten wie `50.1100 8.6800`. Der Locator ist
   ungefähr, das genügt oft und verrät nicht dein Haus.
3. Wähle ein **Symbol** und schreib einen kurzen **Kommentar**.
4. Prüf darunter, was Paxon daraus macht.
5. Klicke auf **Senden**.

Das Ziel ist jetzt `APRS WIDE2-1`: ein Digipeater soll die Bake weiterreichen. Für ein tragbares Gerät mit kleiner Leistung
passt `APRS WIDE1-1 WIDE2-1`. Nimm nicht mehr, sonst belegst du die Frequenz für alle.

Benutzt du für APRS dasselbe Rufzeichen wie zum Verbinden, gib ihm eine andere SSID.

## Regelmäßig senden {#repeat}

Setz ein Häkchen bei **Wiederholen alle** und trag die Minuten ein. Für einen festen Ort genügen 30, bei einer Bake als Text
gern noch mehr.

Solange die Bake läuft, steht rechts in der Menüzeile ein Zeichen dafür. Ein erneutes **Verbindung › Bake** zeigt dann die
Liste deiner Baken: wann jede zuletzt gesendet hat und wann sie wieder sendet. Das Kästchen vor einer Bake schaltet sie aus
und wieder ein; mit **Neu** kommt eine weitere dazu, **Ändern** und **Löschen** gelten für die gewählte.

Wird Paxon beendet, endet auch die Bake, und beim nächsten Start beginnt sie nicht von selbst. Soll sie das, setz ein Häkchen
bei **Auch nach einem Neustart senden**. Denk daran, dass dein Sender dann auch sendet, wenn du nicht am Rechner sitzt.

## Text, der sich ändert {#variables}

Im Text und im Kommentar setzt Paxon bei jeder Aussendung den aktuellen Wert ein:

| Im Text | wird zu |
|---|---|
| `%T`, `%D` | Uhrzeit, Datum |
| `%C` | dein Rufzeichen |
| `%V`, `%U` | Version und Laufzeit von Paxon |
| `%(wetter.txt)` | erste Zeile der Datei `wetter.txt` im Ordner `Beacons` neben der Einstellungsdatei |
| `%%` | ein Prozentzeichen |

Fehlt die Datei oder ist ihre erste Zeile leer, fällt die Bake aus. Die Liste sagt dir das.

## Andere sehen {#others}

APRS-Pakete anderer Stationen übersetzt der [Monitor](page:monitor): Position mit Locator, Kurs, Wetter, Nachrichten. Eine
Karte zeigt Paxon nicht.

::: more
Für Nachrichten über APRS wählst du den Monitor-Kanal und öffnest **Verbinden**: Dort stellst du ein Ziel ein, dem du ohne
Verbindung schreibst.
:::
