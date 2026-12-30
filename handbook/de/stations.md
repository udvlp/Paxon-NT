Die Stationsdatenbank enthält zu jeder Gegenstation Name, Typ und Notizen sowie Einstellungen, die für sie von den allgemeinen
abweichen.

![Die Stationsdatenbank mit dem Eintrag DB0XYZ](scene:stations)

## Einträge anlegen {#add}

1. Wähle **Extras › Stationen** oder **Stationen** in der Befehlsleiste.
2. Klicke auf **Hinzufügen** und gib das Rufzeichen ein.
3. Ergänze rechts die gewünschten Angaben; sie gelten sofort.

Ein Eintrag ohne SSID gilt für alle SSIDs des Rufzeichens, sofern für eine SSID kein eigener besteht.

::: since 4.0.4062
Besteht auf dem aktiven Kanal eine Verbindung, ist der Eintrag der Gegenstation beim Öffnen ausgewählt. Hat sie keinen, steht ihr
Rufzeichen nach **Hinzufügen** bereits im Eingabefeld.
:::

## Name, Typ, Notizen {#general}

**Name**
:   Ersetzt `%n` in [Texten](page:texts#placeholders) und erscheint im Tooltip des Rufzeichens in der Konsole. Die Gegenstation
    kann ihn mit `//name` selbst eintragen.

**Typ**
:   **Terminal**, **Mailbox**, **Digi**, **Convers** oder **Cluster**. Mit **Automatisch** leitet Paxon ihn aus den ersten Zeilen
    ab. Vom Typ hängt ab, ob [Fernsteuerbefehle](page:remote-commands) ausgeführt und Dateien
    [automatisch empfangen](page:receive-files#automatic) werden. Bei falscher Erkennung ist er hier fest einzustellen.

**Notizen**
:   Freier Text, etwa Frequenz, Betreiber und Befehle.

**Firewall**
:   Verhalten bei Verbindungen von dieser Station, siehe [Ankommende Verbindungen](page:incoming#per-station).

**Sprache**
:   Sprache, in der Paxon dieser Station seine Texte sendet: Begrüßung und Abschied, solange sie nicht geändert sind, und Antworten auf
    [Fernsteuerbefehle](page:remote-commands). **Wie Paxon** ist die Sprache des Programms. Eigene Texte bleiben, wie sie sind.

::: since 4.0.4069
Ein geänderter **Typ** wirkt sofort, auch auf eine bestehende Verbindung mit genau diesem Rufzeichen.
:::

## Abweichende Einstellungen {#own}

Die übrigen Seiten entsprechen denen der allgemeinen Einstellungen, gelten aber nur für diese Station:

- **Passwörter**: Anmeldungen, die Paxon beantwortet, siehe [Passwörter](page:passwords).
- **Texte**: eigene Begrüßung und eigener Abschied. Mit **Vorher Standardtext senden** wird zuerst der allgemeine Text
  gesendet.
- **Fernsteuerung**: zugelassene Befehle.
- **Klänge**: mit **Eigener Klang** abweichende Klänge, zum Beispiel bei einem Verbindungsaufbau.

## Einträge entfernen {#remove}

**Entfernen** löscht die Station mit allen Angaben nach Rückfrage. Die Datenbank ist Bestandteil jeder
[Sicherung](page:backup).
