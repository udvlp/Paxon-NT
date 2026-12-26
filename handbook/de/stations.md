Paxon führt eine Datenbank der Stationen, mit denen du zu tun hast. Dort steht, wie sie heißen, was sie sind und was bei
ihnen anders sein soll als bei den übrigen.

![Die Stationsdatenbank mit dem Eintrag DB0XYZ](scene:stations)

## Eine Station eintragen {#add}

1. Wähle **Extras › Stationen** oder den Knopf **Stationen** in der Befehlsleiste.
2. Klicke unter der Liste auf **Hinzufügen** und gib das Rufzeichen ein.
3. Füll rechts aus, was du brauchst. Alles ist freiwillig und gilt sofort.

Das Rufzeichen ohne SSID steht für alle SSIDs der Station. Hat `DL2ABC-7` einen eigenen Eintrag, gilt für diese SSID nur
der.

## Name, Typ, Notizen {#general}

**Name**
:   Er ersetzt `%n` in deiner [Begrüßung](page:incoming#greeting) und steht im Hinweis, wenn du in der Konsole die Maus auf
    das Rufzeichen hältst. Anrufer können ihn mit `//name` selbst eintragen.

**Typ**
:   Was für eine Station das ist: **Terminal**, **Mailbox**, **Digi**, **Convers** oder **Cluster**. Mit **Automatisch**
    erkennt Paxon es an den ersten Zeilen. Davon hängt ab, ob [Fernsteuerbefehle](page:remote-commands) ausgeführt werden
    und ob Dateien [von selbst empfangen](page:receive-files) werden. Stimmt die Erkennung nicht, stell den Typ hier fest
    ein.

**Notizen**
:   Was du dir merken willst: Frequenz, Betreiber, nützliche Befehle.

**Firewall**
:   Ob diese Station dich anrufen darf, siehe [Angerufen werden](page:incoming#per-station).

## Eigene Texte, Klänge und Rechte {#own}

Die übrigen Seiten kennst du aus den Einstellungen. Hier gelten sie nur für diese eine Station:

- **Passwörter**: Anmeldungen, die Paxon für dich beantwortet, siehe [Passwörter](page:passwords).
- **Texte**: eine eigene Begrüßung, ein eigener Abschied. Lässt du **Vorher Standardtext senden** angekreuzt, geht erst
  der allgemeine Text hinaus, dann dieser.
- **Fernsteuerung**: welche Befehle diese Station bei dir benutzen darf.
- **Klänge**: ein eigener Klang, etwa für den Anruf eines Freundes. Setz dazu das Häkchen bei **Eigener Klang**.

Was du nicht änderst, bleibt wie in den Einstellungen.

## Entfernen und mitnehmen {#remove}

**Entfernen** löscht die gewählte Station mit allem, was bei ihr steht; Paxon fragt vorher. Die Datenbank steckt in jeder
[Sicherung](page:backup), so kommt sie auf einen anderen Rechner. Aus Paxon 3 wird sie beim ersten Start übernommen.
