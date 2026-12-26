AGWPE ist die Schnittstelle der AGW Packet Engine, eines alten Programms für Windows, die viele andere übernommen haben. Paxon
benutzt darüber deren Funkkanäle, auch auf einem anderen Rechner.

## Geeignete Programme {#hardware}

| Programm | TCP-Port |
|---|---|
| AGW Packet Engine und Packet Engine Pro | 8000 |
| SoundModem von UZ7HO | 8000, erst in seinen Einstellungen einschalten |
| Dire Wolf | 8000; besser ist das Gerät [Direwolf](page:direwolf) |

Bietet ein Programm auch KISS über TCP an, nimm [KISS](page:direwolf#hardware). AGWPE brauchst du für die, die nur das können.

Dieses Gerät ist noch nicht mit einem echten AGWPE-Programm erprobt. Schreib uns, ob es bei dir geht.

## Was du brauchst {#needs}

- das Programm, eingerichtet und mit deinem Funkgerät erprobt,
- den Rechner, auf dem es läuft, und seinen TCP-Port.

## Anlegen in Paxon {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `AGWPE`.
2. Trag den **Rechner** ein und den **TCP-Port**. Läuft das Programm auf diesem Rechner, bleibt `localhost` stehen.
3. Trag unter **Funkport des Servers** ein, welchen seiner Funkkanäle du meinst. Der erste ist 1.
4. Klicke auf **OK** und dann auf **Übernehmen**.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Funkport des Servers** | der Funkkanal im anderen Programm. Leg für jeden ein eigenes Gerät an. |
| **Benutzer**, **Passwort** | nur wenn das Programm eine Anmeldung verlangt |

TXDELAY und Kanalzugriff stellst du dort im Programm ein.

::: warning
Benutzer und Passwort gehen unverschlüsselt durchs Netz. Benutze sie nur im eigenen Netz und kein Passwort, das du auch
anderswo hast.
:::

## Es klappt nicht? {#trouble}

»Der Server antwortet nicht (Benutzer und Passwort prüfen)«
:   Die Anmeldung fehlt oder ist falsch.

»Der Server hat keinen Funkport …«
:   Nimm eine kleinere Zahl bei **Funkport des Servers**.

»Das ist kein AGWPE-Server (TCP-Port prüfen)«
:   Hinter dem Port steckt etwas anderes, oft der KISS-Port 8001.

Das Gerät wird nicht bereit
:   Läuft das Programm, und ist die Schnittstelle darin eingeschaltet? Auf einem anderen Rechner muss dessen Firewall den Port
    hereinlassen.
