Paxon erkennt die Nachrichtenlisten der gängigen Mailboxsysteme. Nachrichten lassen sich darin zum Lesen oder Löschen markieren;
die zugehörigen Befehle sendet Paxon.

## Liste anfordern {#list}

Listen- und Lesebefehle hängen von der Mailboxsoftware ab:

| Mailbox | Liste | Lesen |
|---|---|---|
| DieBox, OpenBCM, BayBox | `list paxon` | `read paxon 12` |
| FBB, BPQMail | `l` | `r 1234` |

## Nachrichten markieren {#mark}

Erkannte Listenzeilen haben am Rand einen Punkt. Ein Klick markiert die Nachricht zum Lesen, ein weiterer hebt die Markierung
auf.

![Eine Liste in der Mailbox: zwei Nachrichten zum Lesen, eine zum Löschen markiert](scene:mailbox-list)

Mit der Tastatur:

1. `F11` setzt den Cursor auf die letzte Zeile der jüngsten Liste.
2. `R` oder die Leertaste markiert zum Lesen, `E` zum Löschen; dieselbe Taste hebt die Markierung auf.
3. `Enter` sendet die Befehle für alle markierten Nachrichten.
4. `F11` springt zurück ans Ende.

`Strg` und `Pfeil auf` oder `Pfeil ab` wechselt zur vorigen oder nächsten Liste. Das Kontextmenü enthält dieselben Funktionen:
**Nachricht zum Lesen markieren**, **Nachricht zum Löschen markieren** und **Befehle absenden**.

Ob eine Nachricht gelöscht werden darf, entscheidet die Mailbox, in der Regel nur bei eigenen Nachrichten.

## Nachrichten speichern {#save}

1. Starte mit **Datei › Speichern** den Mitschnitt.
2. Rufe die Nachricht ab.
3. Beende den Mitschnitt mit **Speichern**.

In Nachrichten enthaltene Dateien, etwa 7Plus-Teile, erkennt Paxon selbst, siehe [Dateien empfangen](page:receive-files) und
[7Plus](page:seven-plus).

## Nachrichten schreiben {#write}

Der übliche Befehl ist `s` mit Empfänger oder Rubrik, danach fragt die Mailbox den Titel ab. Text lässt sich im Eingabebereich
mit `Strg` und `Enter` vorbereiten oder über den [Senden-Dialog](page:send-files#text) samt Befehl und Endekennung senden.

## Anmeldung mit Passwort {#login}

Paxon beantwortet die Passwortabfragen nach BayCom, MD5 und DieBox, siehe [Passwörter](page:passwords).

::: tip
Erscheinen am Rand keine Punkte, kennt Paxon das Listenformat nicht. Eine Meldung über den Verweis am Ende dieser Seite, mit
einigen Listenzeilen und dem Namen der Mailboxsoftware, genügt, um es zu ergänzen.
:::
