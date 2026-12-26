Baken werden als UI-Frames gesendet, einmalig oder zyklisch, als Text oder APRS-Position.

## Textbake {#text}

1. Wähle **Verbindung › Bake** und in der Liste der Baken **Neu**.
2. Wähle unter **Kanal** den Funkkanal und darunter das Rufzeichen.
3. Lass die Art auf **Text** und gib den Text ein.
4. **Senden** sendet die Bake einmal.

**Ziel und Digipeater** enthält das Ziel, vorgegeben `BEACON`, und dahinter bei Bedarf den Digipeaterpfad wie beim
[Verbinden](page:connecting#path).

## APRS-Position {#aprs}

APRS läuft in Europa überwiegend auf 144,800 MHz mit 1200 Bit/s AFSK.

![Eine Bake als APRS-Position](scene:beacon)

1. Wähle **Verbindung › Bake**, **Neu** und dann **APRS-Position**.
2. Trag unter **Position** den Locator ein, zum Beispiel `JO40IC`, oder Koordinaten wie `50.1100 8.6800`. Mit dem Locator wird
   nur die Mitte des Feldes gesendet, wenn der genaue Standort nicht veröffentlicht werden soll.
3. Wähle **Symbol** und **Kommentar**.
4. Prüfe die Vorschau des Frames und klicke auf **Senden**.

Vorgegeben ist der Pfad `APRS WIDE2-1`, also eine Wiederholung durch einen Digipeater. Für Mobil- und Portabelstationen mit
kleiner Leistung ist `APRS WIDE1-1 WIDE2-1` üblich. Längere Pfade belasten den Kanal unnötig.

Verwende für APRS eine andere SSID als für Verbindungen.

## Zyklisch senden {#repeat}

**Wiederholen alle** legt das Intervall in Minuten fest. Für Feststationen sind 30 Minuten angemessen, für Textbaken eher mehr.

Ein Symbol rechts in der Menüzeile zeigt an, dass Baken aktiv sind. Die Liste unter **Verbindung › Bake** enthält alle zyklischen
Baken mit letzter und nächster Aussendung. Das Kästchen schaltet eine Bake ein und aus; **Neu**, **Ändern** und **Löschen**
verwalten die Einträge.

Baken enden mit dem Programm. **Auch nach einem Neustart senden** setzt sie beim nächsten Start fort; der Sender arbeitet dann
auch unbeaufsichtigt.

## Variablen {#variables}

Text und Kommentar werden bei jeder Aussendung neu ausgewertet:

| Variable | Wert |
|---|---|
| `%T`, `%D` | Uhrzeit, Datum |
| `%C` | eigenes Rufzeichen |
| `%V`, `%U` | Version und Laufzeit von Paxon |
| `%(wetter.txt)` | erste Zeile der Datei `wetter.txt` im Ordner `Beacons` neben der Einstellungsdatei |
| `%%` | Prozentzeichen |

Fehlt die Datei oder ist ihre erste Zeile leer, entfällt die Aussendung; die Liste zeigt den Grund.

## APRS empfangen {#others}

Der [Monitor](page:monitor) dekodiert APRS-Frames: Position mit Locator, Kurs, Wetter, Nachrichten. Eine Kartendarstellung gibt es
nicht; dafür lässt sich ein [APRS-Programm über Paxon](page:other-programs) betreiben.

::: more
UI-Frames von Hand sendest du über den Monitor: Bei gewähltem Monitor stellt **Verbinden** Ziel und Pfad ein.
:::
