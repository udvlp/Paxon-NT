Das Fenster von Paxon hat acht Bereiche. Das Bild zeigt sie während einer Verbindung mit dem Digipeater `DB0XYZ`; die
Zahlen gehören zur Liste darunter.

![Das Hauptfenster während einer Verbindung mit DB0XYZ](scene:main-connected#marks)

1. *Menüzeile*: alles, was Paxon kann.
2. *Dein Rechner und deine Geräte*: rechts der Name des Rechners, auf dem Paxon arbeitet, daneben die Antenne mit dem
   Zustand deiner Anschlüsse.
3. *Befehlsleiste*: die häufigsten Befehle als Knöpfe.
4. *Konsole*: was die Gegenstation schreibt, und was du ihr geschrieben hast.
5. *Eingabebereich*: hier schreibst du.
6. *Kanalleiste*: deine Verbindungen, je Kanal eine.
7. *Monitor*: alles, was auf den Anschlüssen gesendet und gehört wird.
8. *Statuszeile*: wie es um die gewählte Verbindung steht.

Die Grenzen zwischen Konsole, Eingabebereich und Monitor lassen sich mit der Maus verschieben.

## Konsole {#console}

Jeder Kanal hat seine eigene Konsole. Die Farben sagen, von wem ein Text kommt:

| Farbe | Bedeutung |
|---|---|
| Blau | Text der Gegenstation |
| Rot | dein Text |
| Schwarz | Meldungen wie „Verbunden mit DB0XYZ“ |

Der grüne Punkt am Rand markiert den Beginn einer Verbindung. Mit dem Rollbalken oder dem Mausrad liest du zurück.
Ist die Schrift zu klein, vergrößert sie `Strg` und `+`, `Strg` und `-` verkleinert sie, `Strg` und `0` stellt
sie zurück.

## Eingabebereich {#input}

`Enter` sendet die Zeile, in der der Cursor steht. Gesendetes bleibt stehen: Geh mit dem Cursor zurück und drücke noch
einmal `Enter`, dann geht die Zeile wieder hinaus. `Strg` und `Enter` fügt eine neue Zeile ein, ohne zu senden; so
schreibst du einen Text vor.

## Kanäle {#channels}

Ein Kanal ist ein Platz für eine Verbindung. Du kannst mehrere zugleich haben und wechselst mit einem Klick oder mit den
Tasten `F1` bis `F10`. Das Symbol vor dem Rufzeichen zeigt den Zustand:

- ein graues Blatt: der Kanal ist frei,
- ein weißes Blatt: verbunden, alles gelesen,
- ein gelbes Blatt: hier ist etwas angekommen, das du noch nicht gesehen hast.

Wie viele Kanäle es gibt, stellst du unter **Extras › Einstellungen › Allgemein** ein.

## Monitor {#monitor}

Der Monitor zeigt jedes Paket, auch die anderer Stationen: gesendete rot, gehörte blau, ihren Inhalt grün. Eine Zeile wie

```
[000: DB0XYZ > DL1ABC I23+]
```

heißt: Auf dem ersten Anschluss (`000`) sendet `DB0XYZ` an `DL1ABC` ein Paket mit Text (`I`). Für den Anfang genügt es,
auf die Rufzeichen zu achten. Kommen gar keine blauen Zeilen, hörst du niemanden.

`F12` oder ein Klick auf **Monitor** in der Kanalleiste zeigt den Monitor groß, dazu die Liste der gehörten Stationen.

## Statuszeile {#status}

Von links nach rechts:

| Feld | Bedeutung |
|---|---|
| **Verbunden** | der Zustand des Kanals, sonst **Getrennt**, **Verbinde...** oder **Trenne...** |
| leer | die Datei, die gerade gesendet, empfangen oder mitgeschrieben wird |
| `DL1ABC` | dein Rufzeichen auf diesem Kanal |
| `DB0XYZ` | die Gegenstation |
| **Digi** | was für eine Station das ist, sobald Paxon es erkannt hat |
| `T0` | wie oft das letzte Paket wiederholt wurde |
| `U0` | wie viele Pakete noch nicht bestätigt sind |
| `F3` | wie lange Paxon auf eine Bestätigung wartet, in Sekunden |
| `M7` | wie viele Pakete höchstens unbestätigt unterwegs sind |
| leer | Besonderheiten der Verbindung, zum Beispiel `busy` |

Steigen `T` und `U`, ohne wieder zu fallen, ist die Funkstrecke schlecht. Bei `T0` und `U0` ist alles angekommen.

## Rechts in der Menüzeile {#computer}

Dort steht der Name deines Rechners mit dem Zusatz „lokal“. Mehr brauchst du davon nicht zu wissen, solange du Paxon nur
an diesem Rechner benutzt.

Die Antenne daneben hat einen grünen Punkt, wenn alle Anschlüsse bereit sind, und einen roten, wenn einer es nicht ist.
Ein Klick darauf öffnet deine Geräte.

::: more
Vom Laptop aus mit dem Paxon am Funkgerät arbeiten: [Im lokalen Netz](page:lan).
:::
