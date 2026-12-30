Diese Seite behandelt Überwachung, Baken, Sperren und Neustarts des Knotens.

## PaxNet-Status {#status}

**Ansicht › PaxNet-Status** zeigt den laufenden Knoten, auch den eines anderen Rechners.

![Die Nachbarn im Fenster PaxNet-Status](scene:paxnet-status)

| Seite | Inhalt | Aktion |
|---|---|---|
| **Nachbarn** | Zustand, Laufzeit in beiden Richtungen, Kosten, Zahl der Ziele | **Neu aufbauen** setzt den Link zurück |
| **Ziele** | alle erreichbaren Knoten und Stationen mit Kosten und Nachbar | **Suchen** filtert nach Rufzeichen oder Alias |
| **Verbindungen** | Benutzer am Prompt und durchgereichte Verbindungen | **Trennen** beendet eine Verbindung |

Kosten von FlexNet und INP3 sind Laufzeiten in 1/10 s, kleiner ist besser. Bei NET/ROM steht die Qualität mit `Q`, größer ist besser.

::: since 4.0.4069
Bei eingeschalteter [Mailbox](page:paxnet-mailbox) nennt die Zeile über den Seiten die Zahl ihrer Nachrichten, der ungelesenen und ihre Größe.
:::

## Baken {#beacons}

Baken des Knotens stehen unter **Verbindung › Bake**: Wähle als Rufzeichen das von PaxNet. Sie ruhen, solange PaxNet ausgeschaltet ist.
Text, Intervall und Variablen beschreibt [Bake und APRS](page:beacon-aprs).

Über Funk bearbeitet sie der Sysop mit `WRITE B`, je Zeile `Minuten Port Ziel [Digipeater] :Text`:

```
30 1 QST :PaxNet DB0XYZ, JO40AA
```

`*` statt der Portnummer sendet auf allen Kanälen des Knotens. `BEACONS` zeigt jedem Benutzer die Liste.

## Sperrliste {#blocked}

Die Seite **Sperrliste** unter **Extras › PaxNet** enthält je Zeile `[Port:]Muster [Verbindungen]`:

| Zeile | Wirkung |
|---|---|
| `DL1ABC` | gesperrt, alle SSIDs, alle Ports |
| `1:DL1ABC` | gesperrt auf Port 1 |
| `2:DL* 3` | je Station höchstens drei Verbindungen auf Port 2 |
| `N0CALL*` | alle Rufzeichen mit diesem Anfang |

Das Rufzeichen steht ohne SSID. Es gilt die erste passende Zeile. Eingetragene Nachbarn sind nicht betroffen.

## Neustart {#restart}

Beim Beenden sichert PaxNet Nachbarn, Benutzer und durchgereichte Verbindungen und setzt sie nach dem Start fort, sofern höchstens
15 Minuten vergangen sind. Die Stationen bemerken nur eine Pause. Das gilt auch für Aktualisierungen.

Convers-Links über TCP werden neu aufgebaut, die übrigen nach einer Aktualisierung nur dann, wenn sich die Version ändert, die PaxNet im
Convers meldet (`pax-4.0`, ohne die letzte Zahl). Nur so erfahren die Partner die neue. Nach einem Absturz oder Stromausfall sind alle
Verbindungen verloren.

## Protokoll {#log}

`paxon-core.log` im Datenordner enthält Zustandswechsel der Ports und Nachbarn, Anmeldungen und Änderungen des Sysops. Unter
Linux mit systemd steht es zusätzlich im Journal.

## Sicherung {#backup}

Die Einstellungen von PaxNet gehören zur [Sicherung](page:backup). Das Sysop-Passwort ist nur enthalten, wenn Passwörter eingeschlossen
werden.

## Fehlersuche {#trouble}

Der Knoten läuft nach der Abmeldung nicht weiter
:   Paxon endet mit der Sitzung. Für den Dauerbetrieb ist der [Dienst](page:without-window#system-service) nötig.

**PaxNet-Status** fehlt im Menü
:   PaxNet ist ausgeschaltet.

Ein Benutzer blockiert den Kanal
:   Trenne ihn unter **Verbindungen** und begrenze ihn in der Sperrliste.
