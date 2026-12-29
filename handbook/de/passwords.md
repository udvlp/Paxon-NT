Mailboxen und Digipeater authentifizieren Benutzer und Sysops über Challenge-Response-Verfahren, damit das Passwort nie im
Klartext über Funk geht. Paxon berechnet die Antwort aus dem gespeicherten Passwort.

## Ablauf {#how}

Nach einem Befehl wie `priv` oder `sys` sendet die Gegenstation eine Challenge, hier nach BayCom:

```
DB0ABC> 3 7 1 12 5
```

Verlangt sind die Zeichen an den Positionen 3, 7, 1, 12 und 5 des Passworts. Paxon sendet sie sofort, eingebettet in eine Zeile
zufälliger Zeichen.

## Passwort eintragen {#add}

1. Wähle unter **Extras › Stationen** die Gegenstation.
2. Klicke auf der Seite **Passwörter** auf **Hinzufügen**.
3. Wähle das eigene Rufzeichen. Die SSID bleibt unberücksichtigt.
4. Wähle **Art** und **Verfahren**.
5. Trag das Passwort ein; Groß- und Kleinschreibung sowie Leerzeichen sind signifikant.

![Ein Passwort für DB0XYZ](scene:station-password)

**Art**
:   **Benutzer** für die Anmeldung als Benutzer, **Sysop** für die als Betreiber. Ist nur eine Art eingetragen, gilt das
    Passwort für beide.

**Verfahren**
:   Vorgegeben durch die Gegenstation:

| Verfahren | Challenge |
|---|---|
| `BayCom` | fünf Positionen im Passwort |
| `MD5` | Zeichenfolge in eckigen Klammern: `[1234567890]`; Antwort ist der MD5-Hash aus Zeichenfolge und Passwort |
| `DieBox` | Datum und Uhrzeit der letzten Anmeldung; das Passwort ist eine Tabelle aus 1620 Zeichen |

::: since 4.0.4067
Das Verfahren `Winlink` ist die Anmeldung im Terminalbetrieb an einem RMS-Gateway. Nach `login` sendet das Gateway drei Positionen im
Passwort, jede eine Ziffer:

```
Login [718]:
```

Paxon antwortet mit den Zeichen an den Positionen 7, 1 und 8 und drei zufälligen Zeichen, alle in zufälliger Reihenfolge. Trag das
Passwort des Winlink-Kontos bei jedem Gateway ein, das du benutzt; die **Art** spielt keine Rolle.

Die Zeile `;PQ:` in der Begrüßung des Gateways gilt Mailprogrammen wie Winlink Express. Paxon beantwortet sie nicht.
:::

## Zeitfenster der Antwort {#when}

Paxon antwortet nur in den ersten 20 Zeilen nach dem Verbindungsaufbau und in den drei Zeilen nach einem eigenen Befehl: `sys`, `sysop`,
`priv`, `pw`, `password`, `passwd`, `login` oder `//sys`. Eine Gegenstation kann also nicht zu beliebiger Zeit Antworten abfragen.

## Fehlersuche {#trouble}

Paxon antwortet nicht
:   Das Passwort muss beim Rufzeichen der Gegenstation aus der Statuszeile und für das gerade benutzte eigene Rufzeichen
    eingetragen sein.

Die Gegenstation lehnt ab
:   Prüfe das Verfahren und die genaue Schreibweise des Passworts.

::: warning
Die Passwörter stehen unverschlüsselt in der Stationsdatenbank. Gib diese Datei nicht weiter. In eine [Sicherung](page:backup)
gelangen sie nur auf Wunsch und verschlüsselt.
:::
