Eine Sicherung fasst Einstellungen, Stationsdatenbank, Klänge und PGP-Schlüssel der Stationen in einer Datei zusammen. Sie lässt
sich auf jedem unterstützten Betriebssystem einspielen.

## Sicherung erstellen {#make}

![Der Dialog »Sicherung«](scene:backup)

1. Wähle **Datei › Sicherung**.
2. Leg den weiteren Umfang fest:
    - **Texte der Kanäle mitsichern**: Inhalt der Konsolen.
    - **Passwörter und Schlüssel mitsichern, verschlüsselt**: erfordert ein Passwort für die Sicherung. Ohne dieses Passwort sind
      nur die Zugangsdaten verloren, der übrige Inhalt bleibt lesbar.
3. Klicke auf **Sichern** und wähle den Speicherort.

Ohne die zweite Option enthält die Sicherung keine Passwörter.

::: since 4.0.4069
Mit eingebauter Mailbox erscheint zusätzlich **Nachrichten der Mailbox mitsichern**. Nachrichten anderer gehören nicht in fremde Hände.
:::

## Sicherung einspielen {#restore}

1. Wähle **Datei › Sicherung** und klicke auf **Einspielen**.
2. Wähle die Datei. Paxon zeigt Datum und Inhalt an.
3. Gib gegebenenfalls das Passwort der Sicherung ein und klicke auf **Öffnen**.
4. Wähle die zu übernehmenden Teile und klicke auf **Einspielen**.

Paxon trennt alle Verbindungen und startet neu. Der bisherige Stand bleibt mit seinen Passwörtern im Ordner `Backups` neben den
Einstellungen erhalten und lässt sich auf demselben Weg wiederherstellen.

Die Schlüssel, mit denen andere Rechner auf diesen zugreifen, sind eine eigene Auswahl. Übernimm sie nur, wenn der Rechner den gesicherten
ersetzt; zwei Rechner mit denselben Schlüsseln stören sich gegenseitig.

::: tip
Prüfe nach dem Umzug auf einen anderen Rechner unter **Extras › Einstellungen › Geräte** die seriellen Schnittstellen und
Soundkarten; ihre Namen ändern sich in der Regel.
:::

## Diagnosepaket {#diagnosis}

Das **Diagnosepaket** im selben Dialog enthält Protokolle, Versionen, Namen und Größen der Dateien von Paxon und die Einstellungen ohne
Passwörter und Schlüssel, aber mit Rufzeichen und Adressen. Gib es nur gezielt weiter.

## Datenordner {#folders}

| System | Ordner |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

Beende Paxon, bevor du Dateien darin von Hand änderst. Den Inhalt beschreibt [Ordner und Dateien](page:reference#files).
