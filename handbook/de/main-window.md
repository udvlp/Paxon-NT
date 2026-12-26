Das Hauptfenster während einer Verbindung mit `DB0XYZ`:

![Das Hauptfenster während einer Verbindung mit DB0XYZ](scene:main-connected#marks)

1. *Menüzeile*
2. *Rechner und Geräte*: der Rechner, auf dem Paxon arbeitet, daneben das Antennensymbol mit dem Zustand der Geräte
3. *Befehlsleiste*
4. *Konsole* des gewählten Kanals
5. *Eingabebereich*
6. *Kanalleiste*
7. *Monitor*: gesendete und empfangene Frames aller Funkkanäle
8. *Statuszeile*: Zustand der gewählten Verbindung

Die Aufteilung zwischen Konsole, Eingabebereich und Monitor lässt sich mit der Maus ändern.

## Konsole {#console}

Jeder Kanal hat eine eigene Konsole.

| Farbe | Bedeutung |
|---|---|
| Blau | empfangener Text |
| Rot | gesendeter Text |
| Schwarz | Statusmeldungen wie »Verbunden mit DB0XYZ« |

Ein grüner Punkt am Rand markiert den Beginn einer Verbindung. Die Schriftgröße ändern `Strg` und `+` oder `-`, `Strg` und `0`
stellt sie zurück.

## Eingabebereich {#input}

`Enter` sendet die Zeile, in der der Cursor steht. Gesendete Zeilen bleiben stehen und lassen sich mit `Enter` erneut senden.
`Strg` und `Enter` fügt eine Zeile ein, ohne zu senden.

## Kanalleiste {#channels}

Jeder Kanal nimmt eine Verbindung auf. Gewechselt wird mit der Maus oder mit `F1` bis `F10`. Das Symbol zeigt den Zustand:

- graues Blatt: frei,
- weißes Blatt: verbunden, kein ungelesener Text,
- gelbes Blatt: ungelesener Text.

Die Zahl der Kanäle steht unter **Extras › Einstellungen › Allgemein**.

## Monitor {#monitor}

Der Monitor zeigt gesendete Frames rot, empfangene blau und ihren Inhalt grün:

```
[000: DB0XYZ > DL1ABC I23+]
```

Hier sendet `DB0XYZ` auf dem ersten Funkkanal einen I-Frame mit N(R) = 2, N(S) = 3 und gesetztem Poll-Bit an `DL1ABC`. Die
vollständige Notation steht unter [Monitor](page:monitor#line).

`F12` oder **Monitor** in der Kanalleiste zeigt ihn in voller Größe, zusammen mit den gehörten Stationen.

## Statuszeile {#status}

Von links nach rechts:

| Feld | Bedeutung |
|---|---|
| **Verbunden** | Zustand des Kanals, sonst **Getrennt**, **Verbinde...** oder **Trenne...** |
| leer | laufende Übertragung oder Mitschnitt |
| `DL1ABC` | eigenes Rufzeichen auf diesem Kanal |
| `DB0XYZ` | Gegenstation |
| **Digi** | erkannter Stationstyp |
| `T0` | Versuche in Folge ohne Antwort (Tries) |
| `U0` | noch nicht quittierte Frames |
| `F3` | T1 (FRACK) in Sekunden |
| `M7` | Maxframe |
| leer | Zustände wie `busy`, `rbusy`, `reject` oder `polling` |

Wächst `T`, während `U` nicht sinkt, bleiben die Quittungen der Gegenstation aus. Den zeitlichen Verlauf zeigt der
[Link-Inspektor](page:ax25#inspector).

## Rechner und Geräte {#computer}

Der Name rechts in der Menüzeile ist der Rechner, auf dem Paxon arbeitet; »lokal« steht für den eigenen. Das Antennensymbol
zeigt einen grünen Punkt, wenn alle Geräte bereit sind, sonst einen roten. Ein Klick öffnet die Geräteliste.

::: more
Bedienung von einem anderen Rechner aus: [Aufteilung auf zwei Rechner](page:remote-overview).
:::
