Über das TCP-Protokoll der AGW Packet Engine benutzt Paxon die Funkkanäle anderer Programme. Übertragen werden vollständige
AX.25-Frames; Layer 2 läuft in Paxon.

## Geeignete Programme {#hardware}

| Programm | TCP-Port |
|---|---|
| AGW Packet Engine und Packet Engine Pro | 8000 |
| SoundModem von UZ7HO | 8000, in dessen Einstellungen zu aktivieren |
| Dire Wolf | 8000; vorzuziehen ist die Geräteart [KISS über TCP](page:direwolf) |

Bietet ein Programm auch KISS über TCP an, ist [KISS](page:direwolf#hardware) vorzuziehen.

Die Geräteart ist noch nicht mit einem echten AGWPE-Server erprobt; Rückmeldungen sind willkommen.

## Voraussetzungen {#needs}

- ein konfiguriertes Programm mit AGWPE-Server,
- dessen Adresse und TCP-Port.

## Einrichten {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `AGWPE`.
2. Trag **Rechner** und **TCP-Port** ein; `localhost` steht für den eigenen Rechner.
3. Wähle unter **Funkport des Servers** den Funkkanal, beginnend mit 1.
4. Klicke auf **OK** und dann auf **Übernehmen**.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Funkport des Servers** | Funkkanal im anderen Programm; je Kanal ein Gerät |
| **Benutzer**, **Passwort** | nur, wenn der Server eine Anmeldung verlangt |

TXDELAY und Kanalzugriff werden im anderen Programm eingestellt.

::: warning
Benutzer und Passwort werden unverschlüsselt übertragen. Verwende sie nur in vertrauenswürdigen Netzen und nicht für andere Zugänge.
:::

## Fehlersuche {#trouble}

»Der Server antwortet nicht (Benutzer und Passwort prüfen)«
:   Die Anmeldung fehlt oder wurde abgelehnt.

»Der Server hat keinen Funkport …«
:   Der **Funkport des Servers** ist größer als die Zahl seiner Kanäle.

»Das ist kein AGWPE-Server (TCP-Port prüfen)«
:   Am Port antwortet ein anderes Programm, häufig der KISS-Server auf 8001.

Das Gerät wird nicht bereit
:   Paxon versucht es alle 5 Sekunden erneut, der Status nennt den Grund. Prüfe, ob das Programm läuft und sein AGWPE-Server aktiviert ist.
    Auf einem anderen Rechner muss die Firewall den Port freigeben.
