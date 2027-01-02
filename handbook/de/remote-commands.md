Verbundene Stationen steuern Paxon mit Zeilen, die mit `//` beginnen: Sie rufen Stationsinformationen ab, lösen einen Rufton aus
oder greifen auf freigegebene Dateien zu. Welche Befehle zugelassen sind, ist allgemein und je Station einstellbar.

## Beispiele {#example}

```
//h                 Liste der zugelassenen Befehle
//i                 Stationsinformation
//ri                Rufton an deinem Rechner
//r bericht.txt     Datei senden
//q                 Abschiedstext und Verbindungsabbau
```

Antworten beginnen mit `<Paxon>:`. Groß- und Kleinschreibung werden nicht unterschieden, Befehle lassen sich abkürzen.

Ausgeführt werden Befehle nur von Stationen des Typs **Terminal** und solchen mit unbekanntem Typ. Bei Mailboxen und Digipeatern
bleiben sie wirkungslos, damit gelesene Nachrichten keine Befehle auslösen. Den Typ legt die
[Stationsdatenbank](page:stations#general) fest.

## Befehlsübersicht {#commands}

| Befehl | Kürzel | Wirkung | Vorgabe |
|---|---|---|---|
| `//help` | `//h` | listet die zugelassenen Befehle | an |
| `//info` | `//i` | sendet die Stationsinformation | an |
| `//news` | `//ne` | sendet die Neuigkeiten | an |
| `//name Anna` | `//n` | trägt den Namen in die Stationsdatenbank ein | an |
| `//echo Text` | `//e` | sendet den Text zurück | an |
| `//rtt` | `//rt` | misst die Umlaufzeit (RTT) | an |
| `//mheard` | `//mh` | zeigt die zehn zuletzt gehörten Stationen | an |
| `//time` | `//ti` | zeigt Datum und Uhrzeit, auch in UTC | an |
| `//uptime` | `//up` | zeigt die Laufzeit des Programms | an |
| `//ring` | `//ri` | löst den Rufton aus | an |
| `//version` | `//v` | zeigt die Programmversion | an |
| `//comp on` | `//comp` | schaltet die [Kompression](page:remote-commands#compression) der Verbindung ein, `off` schaltet sie aus | an |
| `//sid` | `//sid` | sendet die Programmkennung (SID) | an |
| `//binmode` | `//bin` | zeigt oder wählt das Binärprotokoll: `didadit`, `autobin` | an |
| `//quit` | `//q` | sendet den Abschiedstext und trennt | an |
| `//disconnect` | `//dis` | trennt ohne Abschiedstext | an |
| `//sys` | `//sys` | Anmeldung als Sysop, Voraussetzung für `//delete` | an |
| `//dir` | `//dir` | listet den freigegebenen Ordner | aus |
| `//cd Ordner` | `//cd` | wechselt den Unterordner | aus |
| `//read Datei` | `//r` | sendet eine Datei | aus |
| `//delete Datei` | `//del` | löscht eine Datei, nur nach `//sys` | aus |
| `//cstatus` | `//cs` | zeigt die bestehenden Verbindungen | aus |
| `//activity` | `//ac` | zeigt die Zeit seit der letzten Eingabe | aus |

::: since 4.0.4074
Hast du die Verbindung selbst aufgebaut, steht vor dem Text von `//echo` ein `> `, außer er beginnt mit `//`. So kann eine Nachricht, die
du in einer nicht erkannten Mailbox liest, dort keinen Befehl auslösen.
:::

## Kompression {#compression}

Mit `//comp on` forderst auch du die Gegenstation auf, ab dann jeden I-Frame zu komprimieren; Paxon komprimiert die eigenen ebenso.
`//comp off` beendet das. Das Verfahren ist das von TNT und LinPac und spart bei Text rund ein Drittel.

## Berechtigungen {#allow}

![Die Seite »Fernsteuerung« der Einstellungen](scene:remote-commands)

*Allgemein*
:   **Extras › Einstellungen › Fernsteuerung**

*Je Station*
:   **Extras › Stationen**, Seite **Fernsteuerung**, mit Vorrang vor der allgemeinen Einstellung. Ein Eintrag ohne SSID kann
    Befehle für alle SSIDs sperren, aber nicht zulassen.

Die Texte zu `//info`, `//news` und `//quit` stehen unter **Extras › Einstellungen › Texte**.

## Dateizugriff {#files}

1. Leg unter **Extras › Einstellungen › Dateien** bei **Fernsteuerung** den freigegebenen Ordner fest. Vorgabe ist »Paxon« im
   Ordner für Dokumente.
2. Lass `dir`, `cd` und `read` zu, allgemein oder für einzelne Stationen.

Der Zugriff ist auf diesen Ordner und seine Unterordner beschränkt.

## Sysop-Anmeldung {#sysop}

`//delete` setzt eine Anmeldung mit `//sys` voraus. Das Passwort wird bei der Station eingetragen, die sich anmelden soll:
[Passwörter](page:passwords#add), **Art** **Sysop**, **Verfahren** `MD5`. Die Gegenseite benötigt dasselbe Passwort.

Auf `//sys` sendet Paxon eine Challenge aus zehn Ziffern. Die Gegenseite antwortet innerhalb von fünf Zeilen mit dem MD5-Hash aus
Ziffern und Passwort; Paxon berechnet ihn selbst. Nach drei Fehlversuchen ist die Anmeldung für diese Verbindung gesperrt.

## Sicherheit {#security}

- AX.25 authentifiziert Rufzeichen nicht. Berechtigungen je Station schützen deshalb nicht gegen ein gefälschtes Absenderrufzeichen.
- Challenge und Antwort von `//sys` sind auf dem Kanal mitlesbar und erlauben Offline-Angriffe. Verwende ein langes Passwort, das
  nur hierfür dient.
- Stehen mehr als 100 Frames in der Sendewarteschlange, ignoriert Paxon weitere Befehle.
