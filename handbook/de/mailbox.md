In einer Mailbox liegen Nachrichten, sortiert nach *Rubriken*. Du lässt dir eine Liste zeigen, liest, was dich angeht, und
löschst Erledigtes. Paxon erkennt solche Listen und spart dir das Abtippen der Nummern.

## Eine Liste holen {#list}

Verbinde dich mit der Mailbox und fordere eine Liste an. Der Befehl hängt von ihrer Software ab:

| Mailbox | Liste | Lesen |
|---|---|---|
| DieBox, OpenBCM, BayBox | `list paxon` | `read paxon 12` |
| FBB, BPQMail | `l` | `r 1234` |

`help` erklärt in fast jeder, was sie kennt.

## Nachrichten ankreuzen {#mark}

Vor jeder Zeile, die Paxon als Nachricht erkennt, steht am Rand ein kleiner Punkt. Ein Klick darauf macht daraus ein
Häkchen: *lesen*. Noch ein Klick nimmt es weg.

![Eine Liste in der Mailbox: zwei Nachrichten zum Lesen, eine zum Löschen markiert](scene:mailbox-list)

Mit der Tastatur geht es schneller:

1. Drück `F11`. Der Cursor springt auf die letzte Zeile der jüngsten Liste.
2. Geh mit den Pfeiltasten durch die Liste. `R` oder die Leertaste markiert zum Lesen, `E` zum Löschen. Noch einmal
   dieselbe Taste nimmt die Markierung weg.
3. Drück `Enter`. Paxon schickt der Mailbox die Befehle für alles, was markiert ist.
4. `F11` bringt dich zurück ans Ende.

`Strg` und `Pfeil auf` springt zur Liste davor, `Strg` und `Pfeil ab` wieder vor. Dasselbe steht im Menü der rechten
Maustaste: **Nachricht zum Lesen markieren**, **Nachricht zum Löschen markieren** und **Befehle absenden**.

Löschen lässt eine Mailbox dich nur, was dir gehört: Nachrichten von dir oder an dich.

## Eine Nachricht aufheben {#save}

1. Wähle **Datei › Speichern** und einen Namen für die Datei.
2. Lass dir die Nachricht zeigen.
3. Klicke noch einmal auf **Speichern**, dann ist die Datei fertig.

Enthält die Nachricht eine Datei, etwa mit 7Plus, erkennt Paxon sie von selbst. Dazu mehr unter
[Dateien empfangen](page:receive-files) und [7Plus](page:seven-plus).

## Eine Nachricht schreiben {#write}

Der Befehl dafür ist meist `s` mit Empfänger, danach fragt die Mailbox nach dem Titel. Schreib den Text ruhig vorher:
entweder mit `Strg` und `Enter` im Eingabebereich, oder im [Senden-Dialog](page:send-files#text), der auch das Zeichen fürs
Ende anhängen kann.

## Anmelden mit Passwort {#login}

Verlangt die Mailbox ein Passwort, kann Paxon die Antwort selbst ausrechnen: [Passwörter](page:passwords).

::: tip
Der Punkt am Rand fehlt? Dann kennt Paxon das Format der Liste nicht. Melde es über den Verweis
am Ende dieser Seite, mit ein paar Zeilen der Liste und dem Namen der Mailbox-Software, dann lernt Paxon sie.
:::
