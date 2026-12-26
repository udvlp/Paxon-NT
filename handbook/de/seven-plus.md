7Plus verwandelt eine Datei in Text, damit sie als gewöhnliche Nachricht in einer Mailbox liegen kann. Große Dateien werden
dabei zu mehreren Teilen. Früher brauchte man dafür ein eigenes Programm, Paxon macht es selbst.

## Empfangen {#receive}

Lies die Nachrichten mit den Teilen in der Mailbox, am schnellsten mit den [Häkchen in der Liste](page:mailbox#mark). Die
Reihenfolge ist egal. Teile erkennst du an Endungen wie `.p01`, `.p02`, eine Datei in einem Stück an `.7pl`.

Paxon speichert jeden Teil in deinem Ordner für Empfang und meldet, welche noch fehlen. Ist der letzte da, setzt es die
Datei zusammen und schreibt „7Plus-Datei dekodiert“ in die Konsole. Die Teile löscht es danach.

Beides lässt sich unter **Extras › Einstellungen › Dateien** abschalten: **Teile automatisch zusammensetzen** und
**Teile danach löschen**.

## Wenn etwas beschädigt ist {#damaged}

Jede Zeile hat eine Prüfsumme. Ein einzelnes falsches Zeichen repariert Paxon selbst. Sind Zeilen verloren, schreibt es
einen *Fehlerbericht*, eine kleine Datei mit der Endung `.err`:

1. Schick den Fehlerbericht als Nachricht an den, von dem die Datei stammt.
2. Er schickt eine *Korrekturdatei* mit der Endung `.cor`, die nur die fehlenden Zeilen enthält.
3. Lies sie wie die Teile. Paxon ergänzt die Zeilen und setzt die Datei zusammen.

Lösch die Teile bis dahin nicht.

## Senden {#send}

1. Verbinde dich mit der Mailbox und wähle **Datei › Senden**.
2. Wähle das Protokoll **7Plus** und auf der nächsten Seite die Datei. Sie darf höchstens 8 MB groß sein.
3. Trag im Schritt danach unter **Text vorher** den Befehl für eine Nachricht ein, etwa `s bilder@dl %n (%p/%q)`,
   und unter **Text nachher** `^Z`. Dann wird aus jedem Teil von selbst eine Nachricht. Beides gibt es auch als
   **Vorlagen**.
4. Klicke auf **Fertigstellen**.

Den genauen Befehl für neue Nachrichten zeigt dir `help` in der Mailbox.

## Jemand braucht Zeilen noch einmal {#correction}

Bekommst du einen Fehlerbericht zu einer Datei, die du gesendet hast, macht Paxon die Korrekturdatei von selbst und fragt, ob
es sie gleich senden soll. Dazu muss die Datei noch dort liegen, von wo du sie gesendet hast, und unverändert sein.

::: tip
Zwischen zwei Paxon-Stationen, die direkt verbunden sind, brauchst du 7Plus nicht. Didadit ist schneller und macht nach
einem Abbruch weiter.
:::
