Paxon NT löst Paxon 3 ab und lässt sich parallel dazu installieren. Beim ersten Start unter Windows übernimmt es dessen
Einstellungen und Stationsdatenbank.

## Übernommene Daten {#taken}

- eigene Rufzeichen, Kanäle, Anzeige, Farben und Monitorfilter,
- Geräte mit ihren Parametern,
- Ordner, Texte, Fernsteuerung und Klänge,
- Stationsdatenbank mit Namen, Passwörtern und Notizen,
- Fensterpositionen und zuletzt gerufene Stationen.

Die Übernahme erfolgt einmalig; Paxon 3 bleibt dabei unverändert. Spätere Änderungen dort werden nicht mehr übertragen. Beide
Programme können nicht gleichzeitig dieselbe serielle Schnittstelle belegen.

## Umzug auf einen anderen Rechner {#other-system}

1. Installiere Paxon NT auf dem alten Rechner und starte es einmal, damit es die Daten aus Paxon 3 übernimmt.
2. Erstelle mit **Datei › Sicherung** eine Sicherung einschließlich der Passwörter.
3. Spiel sie auf dem neuen Rechner ein, siehe [Sicherung und Umzug](page:backup).

Prüfe danach die Schnittstellen unter **Extras › Einstellungen › Geräte**: Aus `COM3` wird unter Linux zum Beispiel
`/dev/ttyUSB0`.

Läuft Paxon NT auf dem alten Rechner nicht, exportiere mit `regedit` den Schlüssel
`HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon` als `paxon3.reg` und importiere ihn auf dem neuen Rechner mit
`paxon --import-reg paxon3.reg`, unter Windows mit dem vollen Pfad `"C:\Program Files\Paxon\paxon.exe"`. Die
Stationsdatenbank ist in diesem Export nicht enthalten.

## Unterschiede {#different}

| Paxon 3 | Paxon NT |
|---|---|
| nur Windows | Linux, macOS und Windows |
| Soundkarte nur über ein Zusatzprogramm | integriertes [Soundmodem](page:soundmodem) mit FX.25 und IL2P |
| Einstellungen in der Registry | TOML-Dateien, siehe [Ordner und Dateien](page:reference#files) |
| Rasterschrift in festen Größen | skalierbare Schrift von 75 bis 300 %, Rasterschrift weiterhin wählbar |
| Windows-1252 | zusätzlich UTF-8, je Verbindung einstellbar |

Neu sind außerdem die [Liste der gehörten Stationen](page:heard-follow), das Mitlesen fremder Verbindungen,
[Bake und APRS](page:beacon-aprs), der [Link-Inspektor](page:ax25#inspector), das Verkleinern von Bildern beim
[Senden](page:send-files) und YAPP.

::: tip
Die Rasterschrift von Paxon 3 erhältst du, wenn du unter **Extras › Einstellungen › Anzeige** das Häkchen bei
**Moderne Schrift** entfernst.
:::
