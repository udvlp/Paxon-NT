Eine verbundene Station kann Paxon Fragen stellen, auch wenn du nicht am Rechner sitzt: Sie schreibt eine Zeile, die mit `//`
beginnt, und Paxon antwortet. So bekommt sie deine Stationsbeschreibung, ruft dich mit einem Klang herbei oder holt sich eine
Datei, wenn du das erlaubst.

## So sieht es aus {#example}

Links, was die andere Station schreibt, rechts, was geschieht:

```
//h                 die Liste der erlaubten Befehle
//i                 dein Text über die Station
//ri                bei dir klingelt es
//r bericht.txt     die Datei wird gesendet
//q                 dein Abschiedstext, dann die Trennung
```

Antworten von Paxon beginnen mit `<Paxon>:`. Groß- und Kleinschreibung sind egal, und jeder Befehl lässt sich abkürzen.

Paxon hört nur auf Stationen vom Typ **Terminal** oder solche, deren Typ es nicht kennt, nicht auf Mailboxen und
Digipeater. Sonst könnte ein Text in einer Mailbox Befehle auslösen. Den Typ stellst du in der
[Stationsdatenbank](page:stations) ein.

## Die Befehle {#commands}

| Befehl | Kürzel | Wirkung | Ab Werk |
|---|---|---|---|
| `//help` | `//h` | zeigt die erlaubten Befehle | an |
| `//info` | `//i` | sendet deinen Text über die Station | an |
| `//news` | `//ne` | sendet deinen Text mit Neuigkeiten | an |
| `//name Anna` | `//n` | trägt den Namen in deine Stationsdatenbank ein | an |
| `//echo Text` | `//e` | sendet den Text zurück | an |
| `//rtt` | `//rt` | misst die Laufzeit hin und zurück | an |
| `//mheard` | `//mh` | zeigt die zuletzt gehörten Stationen | an |
| `//time` | `//ti` | zeigt Datum und Uhrzeit, auch in UTC | an |
| `//uptime` | `//up` | zeigt, wie lange Paxon läuft | an |
| `//ring` | `//ri` | ruft dich mit einem Klang an den Platz | an |
| `//version` | `//v` | nennt die Version von Paxon | an |
| `//comp on` | `//comp` | schaltet die Kompression der Verbindung ein, `off` schaltet sie aus | an |
| `//sid` | `//sid` | sendet die Kennung des Programms | an |
| `//binmode` | `//bin` | zeigt oder wählt das Protokoll für Dateien: `didadit`, `autobin` | an |
| `//quit` | `//q` | sendet deinen Abschiedstext und trennt | an |
| `//disconnect` | `//dis` | trennt sofort | an |
| `//sys` | `//sys` | meldet als Sysop an, nötig für `//delete` | an |
| `//dir` | `//dir` | listet deinen freigegebenen Ordner | aus |
| `//cd Ordner` | `//cd` | wechselt den Ordner darin | aus |
| `//read Datei` | `//r` | sendet eine Datei daraus | aus |
| `//delete Datei` | `//del` | löscht eine Datei darin, nur nach `//sys` | aus |
| `//cstatus` | `//cs` | zeigt deine bestehenden Verbindungen | aus |
| `//activity` | `//ac` | zeigt, wie lange deine letzte Eingabe her ist | aus |

## Erlauben und verbieten {#allow}

![Die Seite „Fernsteuerung“ der Einstellungen](scene:remote-commands)

*Für alle*
:   **Extras › Einstellungen › Fernsteuerung**: ein Häkchen je Befehl.

*Für eine Station*
:   **Extras › Stationen**, die Station wählen, Seite **Fernsteuerung**. Was dort steht, geht vor. Ein Eintrag ohne SSID kann
    Befehle für alle SSIDs verbieten, aber nicht erlauben.

Die Texte zu `//info`, `//news` und `//quit` schreibst du unter **Extras › Einstellungen › Texte**.

## Dateien freigeben {#files}

1. Such dir einen Ordner aus, in dem nur liegt, was jeder lesen darf. Ab Werk ist es „Paxon“ in deinen Dokumenten.
2. Trag ihn unter **Extras › Einstellungen › Dateien** bei **Fernsteuerung** ein.
3. Erlaube `dir`, `cd` und `read`.

An Dateien außerhalb dieses Ordners kommt niemand heran.

## Löschen nur mit Anmeldung {#sysop}

`//delete` verlangt vorher `//sys`. Das Passwort dafür trägst du bei der Station ein, die sich anmelden soll:
[Passwörter](page:passwords#add), **Art** **Sysop**, **Verfahren** `MD5`. Dasselbe Passwort braucht die andere Seite.

Paxon schickt auf `//sys` zehn zufällige Ziffern. Die andere Seite antwortet innerhalb von fünf Zeilen mit der MD5-Summe aus
diesen Ziffern und dem Passwort; ein Paxon dort macht das von selbst. Nach drei falschen Antworten ist bis zur nächsten
Verbindung Schluss.

## Sicherheit {#security}

- Rufzeichen lassen sich fälschen. Erlaube nur, was jede Station dürfen soll.
- Ziffern und Antwort von `//sys` gehen offen über Funk. Nimm ein langes Passwort, das du sonst nirgends benutzt.
- Warten schon mehr als 100 Pakete aufs Senden, überhört Paxon weitere Befehle.
