Paxon NT setzt Paxon 3 fort. Es sieht ihm ähnlich, liest seine Einstellungen und kann neben ihm installiert sein. Beim
ersten Start unter Windows übernimmt es alles von selbst.

## Was übernommen wird {#taken}

- eigene Rufzeichen, Kanäle, Anzeige und Farben, Monitor,
- Geräte mit ihren Einstellungen,
- Ordner, Texte, Fernsteuerung und Klänge,
- die Stationsdatenbank mit Namen, Passwörtern und Notizen,
- Fensterplätze und die zuletzt gerufenen Stationen.

An Paxon 3 ändert sich dabei nichts. Du kannst es weiter benutzen, nur nicht beide zugleich am selben TNC. Was du nach
dem ersten Start in Paxon 3 änderst, kommt nicht mehr herüber.

## Auf einen anderen Rechner {#other-system}

Für einen neuen PC, einen Mac oder Linux nimmst du alles in einer Sicherung mit:

1. Installiere Paxon NT auf dem alten Rechner und starte es einmal. Es übernimmt alles aus Paxon 3.
2. Mach dort mit **Datei › Sicherung** eine Sicherung, mit den Passwörtern.
3. Spiel sie auf dem neuen Rechner ein. Beides steht Schritt für Schritt unter [Sicherung und Umzug](page:backup).

Prüfe danach unter **Extras › Einstellungen › Geräte** die Schnittstellen: Aus `COM3` wird unter Linux zum Beispiel
`/dev/ttyUSB0`.

Lässt sich Paxon NT auf dem alten Rechner nicht starten, genügt auch ein Export aus der Registry; die
Stationsdatenbank ist dann nicht dabei. Exportiere mit `regedit` den Schlüssel
`HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon` als `paxon3.reg` und starte Paxon auf dem neuen Rechner im Terminal mit
`paxon --import-reg paxon3.reg`. Unter Windows schreibst du statt `paxon` den ganzen Pfad,
`"C:\Program Files\Paxon\paxon.exe"`.

## Was anders ist {#different}

| In Paxon 3 | In Paxon NT |
|---|---|
| nur Windows | Linux, macOS und Windows |
| Soundkarte nur mit einem Zusatzprogramm | [Soundkarte als Modem](page:soundmodem) eingebaut |
| Einstellungen in der Registry | Dateien in einem Ordner, siehe [Sicherung und Umzug](page:backup) |
| eine Schrift in festen Größen | glatte Schrift von 75 bis 300 %, die alte gibt es weiter |
| Windows-1252 | dazu UTF-8, je Verbindung umstellbar |

Neu sind außerdem die [Liste der gehörten Stationen](page:heard-follow), das Mitlesen fremder Verbindungen, die
[Bake und APRS](page:beacon-aprs), das Verkleinern von Bildern beim [Senden](page:send-files) und YAPP.

::: tip
Die moderne Schrift gefällt dir nicht? Nimm unter **Extras › Einstellungen › Anzeige** das Häkchen bei **Moderne Schrift**
weg, dann sieht der Text aus wie in Paxon 3.
:::

## Weiter {#next}

Sieh nach, ob das Antennensymbol rechts in der Menüzeile einen grünen Punkt hat. Dann geht es weiter wie gewohnt; ein
Rundgang ist [das Fenster im Überblick](page:main-window).
