7Plus kodiert Binärdateien als Text, damit sie sich als Nachrichten in Mailboxen ablegen und weiterleiten lassen. Paxon enthält
Kodierer, Dekodierer und Fehlerkorrektur; ein externes Programm ist nicht nötig.

## Empfangen {#receive}

Lies die Nachrichten mit den Teilen in beliebiger Reihenfolge, am besten über die [Markierungen in der Liste](page:mailbox#mark).
Teile tragen die Endungen `.p01`, `.p02` und so weiter, eine ungeteilte Datei `.7pl`.

Paxon speichert die Teile im Empfangsordner und meldet, welche noch fehlen. Mit dem letzten dekodiert es die Datei, meldet
»7Plus-Datei dekodiert« und löscht die Teile.

Beides ist unter **Extras › Einstellungen › Dateien** abschaltbar: **Teile automatisch zusammensetzen** und **Teile danach löschen**
(`decode_7plus` und `delete_7plus_parts` unter `[files]` in `paxon.toml`).

## Fehlerkorrektur {#damaged}

Jede Zeile trägt eine Prüfsumme. Einzelne Zeichenfehler korrigiert Paxon selbst. Fehlen Zeilen oder sind sie nicht korrigierbar,
schreibt es einen *Fehlerbericht* (`.err`):

1. Sende den Fehlerbericht als Nachricht an den Absender der Datei.
2. Er erzeugt daraus eine *Korrekturdatei* (`.cor`) mit den fehlenden Zeilen.
3. Lies die Korrekturdatei. Paxon ergänzt die Zeilen und dekodiert die Datei.

Die Teile müssen bis dahin im Empfangsordner bleiben. Fehlerbericht und Korrekturdatei entsprechen denen von 7PLUS 2.25.

## Senden {#send}

1. Wähle auf dem Kanal der Mailbox **Datei › Senden** und das Protokoll **7Plus**.
2. Wähle die Datei, höchstens 8 MB.
3. Trag im folgenden Schritt unter **Text vorher** den Sendebefehl ein, etwa `s bilder@dl %n (%p/%q)`, und unter
   **Text nachher** die Endekennung `^Z`. So wird jeder Teil eine eigene Nachricht. Beides steht auch unter **Vorlagen**.
4. Klicke auf **Fertigstellen**.

Die Syntax des Sendebefehls hängt von der Mailboxsoftware ab.

## Korrekturdatei erzeugen {#correction}

Empfängst du einen Fehlerbericht zu einer von dir gesendeten Datei, erzeugt Paxon die Korrekturdatei und bietet an, sie zu senden.
Voraussetzung ist, dass die Originaldatei unverändert am selben Ort liegt.

::: tip
Bei einer direkten Verbindung zwischen zwei Terminals ist Didadit vorzuziehen: Es überträgt binär, also mit weniger Overhead, und
kann Übertragungen wieder aufnehmen.
:::
