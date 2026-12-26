Eine Sicherung ist eine einzige Datei mit allem, was du in Paxon eingestellt hast. Du brauchst sie für den Tag, an dem die
Festplatte stirbt, und für den Umzug auf einen neuen Rechner, auch von Windows auf den Mac oder Linux.

## Sichern {#make}

![Der Dialog »Sicherung«](scene:backup)

1. Wähle **Datei › Sicherung**.
2. Entscheide, was außer den Einstellungen, Stationen, Klängen und PGP-Schlüsseln der Stationen hineinsoll:
    - **Texte der Kanäle mitsichern**: alles, was in den Konsolen steht.
    - **Passwörter und Schlüssel mitsichern, verschlüsselt**: dann gibst du ein Passwort für die Sicherung ein. Vergisst du
      es, sind die Passwörter darin verloren, der Rest nicht.
3. Klicke auf **Sichern** und wähle, wohin. Am besten nicht auf dieselbe Festplatte.

Ohne den zweiten Haken fehlen die Passwörter in der Sicherung ganz.

## Einspielen {#restore}

1. Installiere Paxon auf dem neuen Rechner und starte es.
2. Wähle **Datei › Sicherung** und klicke auf **Einspielen**.
3. Wähle die Datei. Paxon zeigt, von wann sie ist und was sie enthält.
4. Gib das Passwort der Sicherung ein und klicke auf **Öffnen**, falls Passwörter darin sind.
5. Kreuz an, was du übernehmen willst, und klicke auf **Einspielen**.

Paxon trennt alle Verbindungen, startet neu und ist auf dem Stand der Sicherung. Was vorher da war, liegt im Ordner `Backups`
neben deinen Einstellungen und lässt sich auf dieselbe Weise zurückholen.

::: tip
Sieh nach dem Umzug unter **Extras › Einstellungen › Geräte** nach: Serielle Schnittstellen und Soundkarten heißen auf dem
neuen Rechner meist anders.
:::

## Das Diagnosepaket {#diagnosis}

Suchst du mit jemandem einen Fehler, hilft das **Diagnosepaket** im selben Dialog: die Protokolle von Paxon und deine
Einstellungen, ohne Passwörter und Schlüssel. Rufzeichen und Adressen stehen darin; schick es also nur an Leute, denen du das
zeigen willst.

## Wo die Dateien liegen {#folders}

| System | Ordner |
|---|---|
| Windows | `%APPDATA%\Paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Linux | `~/.config/paxon` |

Von Hand brauchst du daran nichts zu tun. Änderst du dort doch einmal etwas, beende Paxon vorher.
