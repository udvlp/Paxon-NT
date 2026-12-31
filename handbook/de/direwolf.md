Diese Geräteart verbindet Paxon per KISS über TCP mit Dire Wolf oder einem anderen Softwaremodem, lokal oder auf einem anderen
Rechner. Layer 2 läuft in Paxon.

::: since 4.0.4070
Die Geräteart heißt `KISS über TCP`, bis Version 4.0.4069 hieß sie `Direwolf`.
:::

Für den Betrieb einer Soundkarte allein ist Dire Wolf nicht nötig; dafür enthält Paxon ein eigenes [Soundmodem](page:soundmodem).

## Geeignete Programme {#hardware}

| Programm | TCP-Port |
|---|---|
| Dire Wolf | 8001 |
| SoundModem von UZ7HO | 8100, in dessen Einstellungen zu aktivieren |
| QtSoundModem | nach dessen Einstellungen |
| `ser2net` mit einem KISS-TNC | nach dessen Konfiguration |

Entwickelt ist die Geräteart für Dire Wolf. Mit den genannten Programmen selbst ist sie noch nicht erprobt.

## Voraussetzungen {#needs}

- ein konfiguriertes Softwaremodem,
- Adresse und TCP-Port seines KISS-Servers.

## Einrichten {#setup}

![Die Eigenschaften eines Geräts für KISS über TCP](scene:direwolf)

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `KISS über TCP`.
2. Trag unter **Rechner** Adresse oder Namen ein; `localhost` steht für den eigenen Rechner.
3. **KISS-Port** wählt den Funkkanal des Programms, beginnend mit 0.
4. Klicke auf **OK** und dann auf **Übernehmen**.

Der Status nennt ab Dire Wolf 1.7 dessen Version. Ist der Server nicht erreichbar, wiederholt Paxon den Verbindungsaufbau alle fünf
Sekunden.

## Dire Wolf automatisch starten {#start}

1. Aktiviere **Direwolf starten, wenn er auf diesem Rechner nicht läuft**.
2. Trag unter **Programm** den vollständigen Pfad ein, wenn `direwolf` nicht im Suchpfad liegt.
3. Gib unter **Konfigurationsdatei** die `direwolf.conf` an.

Unter Windows läuft Dire Wolf in einem eigenen Konsolenfenster. Es läuft nach dem Beenden von Paxon weiter. Nach einem Absturz startet
Paxon es neu, höchstens einmal je Minute.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Parameter an TNC senden** | überträgt TXDELAY, Persistenz und Slottime; ohne Häkchen gelten die Werte aus `direwolf.conf` |
| **TXDELAY** | Vorlauf nach dem Tasten in Einheiten von 10 ms; 30 sind 300 ms |

## Fehlersuche {#trouble}

Das Gerät wird nicht bereit
:   Prüfe, ob das Programm läuft und der Port stimmt; bei Dire Wolf steht er in `direwolf.conf` unter `KISSPORT`. Auf einem anderen
    Rechner muss die Firewall ihn freigeben.

Dire Wolf startet nicht
:   Prüfe den Programmpfad und starte Dire Wolf mit derselben Konfigurationsdatei in einem Terminal, um die Fehlermeldung zu sehen.

Der Sender wird nicht getastet
:   Die PTT steuert Dire Wolf; prüfe die Zeile `PTT` in `direwolf.conf`.
