Manche Mailboxen und Digipeater wollen wissen, ob du es wirklich bist. Ein Passwort im Klartext wäre über Funk für alle
lesbar. Deshalb stellen sie eine Frage, die nur beantworten kann, wer das Passwort kennt. Paxon rechnet die Antwort für dich
aus.

## Wie das aussieht {#how}

Du gibst zum Beispiel `priv` oder `sys` ein, und die Gegenstation schickt Zahlen:

```
DB0ABC> 3 7 1 12 5
```

Gemeint sind das dritte, siebte, erste, zwölfte und fünfte Zeichen deines Passworts. Kennt Paxon es, sendet es die Antwort
sofort, versteckt in einer Zeile aus zufälligen Zeichen. Wer mithört, kann damit nichts anfangen, und beim nächsten Mal
sind es andere Zahlen.

## Ein Passwort eintragen {#add}

1. Wähle **Extras › Stationen** und links die Mailbox oder den Digipeater.
2. Klicke auf der Seite **Passwörter** auf **Hinzufügen**.
3. Wähle dein Rufzeichen. Die SSID spielt keine Rolle.
4. Wähle **Art** und **Verfahren** wie unten beschrieben.
5. Schreib das Passwort genau so ab, wie du es bekommen hast, mit Groß- und Kleinschreibung, und klicke auf **OK**.

![Ein Passwort für DB0XYZ](scene:station-password)

**Art**
:   **Benutzer** für deine Anmeldung als gewöhnlicher Nutzer, **Sysop** für die als Betreiber. Hast du nur eins von beiden
    eingetragen, nimmt Paxon es für beides.

**Verfahren**
:   Welche Rechnung die Gegenstation erwartet. Ihr Betreiber weiß es:

| Verfahren | Die Gegenstation schickt |
|---|---|
| `BayCom` | fünf Zahlen, wie im Beispiel oben |
| `MD5` | eine Zeichenfolge in eckigen Klammern: `[1234567890]` |
| `DieBox` | Datum und Uhrzeit deiner letzten Anmeldung; das Passwort ist eine lange Tabelle aus 1620 Zeichen |

## Wann Paxon antwortet {#when}

Nur wenn eine Frage zu erwarten ist: in den ersten 20 Zeilen nach dem Verbinden und in den drei Zeilen nach einem Befehl
wie `sys`, `priv`, `pw` oder `password`. So kann dir niemand später im Gespräch eine Antwort entlocken.

## Es klappt nicht? {#trouble}

Paxon antwortet gar nicht
:   Sieh nach, ob das Passwort beim richtigen Rufzeichen steht: bei dem der Gegenstation, so wie es in der Statuszeile
    steht, und für dein eigenes, mit dem du gerade verbunden bist.

Die Gegenstation lehnt ab
:   Meist ist das Verfahren falsch oder ein Zeichen im Passwort. Leerzeichen am Anfang und Ende zählen mit.

::: warning
Die Passwörter liegen lesbar in der Stationsdatenbank auf deinem Rechner. Gib die Datei nicht weiter. In eine
[Sicherung](page:backup) kommen sie nur, wenn du es willst, und dann verschlüsselt.
:::
