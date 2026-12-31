TNC oder Soundkarte kann nur ein Programm zugleich öffnen. Paxon stellt seine Funkkanäle deshalb anderen Programmen über einen KISS-
und einen AGWPE-Server zur Verfügung, etwa für eine APRS-Karte.

::: since 4.0.4071
Skripte und KI-Agenten haben eine eigene Schnittstelle, siehe [Skripte und KI-Agenten](page:scripts).
:::

## Einschalten {#switch-on}

1. Klicke rechts in der Menüzeile auf den Rechnernamen und wähle **Für andere Rechner freigeben**.
2. Aktiviere auf der Seite **KISS-Server** die Option **KISS-Server einschalten**.
3. Klicke auf **Übernehmen**. Darunter steht die Adresse des Servers.
4. Wähle im anderen Programm *KISS über TCP* (auch *TCPKISS* oder *Network KISS*) mit der Adresse `127.0.0.1` und dem Port `8001`.

![Die Seite »KISS-Server« mit einem verbundenen Programm](scene:kiss-server)

Die Seite listet die verbundenen Programme auf. Ihre gesendeten Frames erscheinen im [Monitor](page:monitor).

## KISS oder AGWPE {#which}

| Seite | Anwendung |
|---|---|
| **KISS-Server** | Programme, die einen KISS-TNC über TCP ansprechen; Layer 2 liegt beim Programm |
| **AGWPE-Server** | Programme für die AGW Packet Engine; zusätzlich Verbindungen über Layer 2 von Paxon und Monitordaten |

Beide Server können gleichzeitig laufen. Üblich sind Port 8001 für KISS und 8000 für AGWPE. Für APRS eignen sich beide.

::: since 4.0.4065
Sendet ein Programm über KISS mit ACKMODE, bestätigt Paxon jeden Frame, sobald er ausgesendet ist.
:::

## Verbindungen {#connections}

Über den AGWPE-Server kann ein Programm Verbindungen aufbauen und unter seinem angemeldeten Rufzeichen annehmen. Vergib dafür eine
SSID, die Paxon nicht benutzt: Verbindungen an eigene Rufzeichen von Paxon gehen immer an Paxon. Melden zwei Programme dasselbe
Rufzeichen an, erhält es das erste.

Diese Verbindungen belegen keinen Kanal in Paxon. Die Seite **AGWPE-Server** zeigt sie beim jeweiligen Programm. Endet das Programm,
trennt Paxon seine Verbindungen.

Programme mit eigenem Layer 2 können Verbindungen auch über KISS führen, nicht jedoch über Hostmode-TNCs und FlexNet.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Nur Programme auf diesem Rechner** | Zugriff nur lokal |
| **Auch Programme im lokalen Netz** | Zugriff von anderen Rechnern über die Adresse dieses Rechners |
| **Nur diese Adressen** | Beschränkung auf Adressen oder Netze, durch Kommas getrennt, zum Beispiel `192.168.1.0/24`; leer: alle |
| **Kanal** | ein Funkkanal oder **Alle Kanäle**; dann wählt das Programm über die Portnummer, die Zuordnung zeigt die Liste darunter |
| **Programme bekommen auch, was Paxon und andere Programme senden** | ohne Häkchen erhalten sie nur empfangene Frames |

::: warning
KISS und AGWPE kennen keine wirksame Authentifizierung. Wer den Port erreicht, kann über deine Funkgeräte senden. Öffne ihn nur in
vertrauenswürdigen Netzen, möglichst nur für einzelne Adressen, und leite ihn nicht aus dem Internet weiter.
:::

## Fehlersuche {#trouble}

»Läuft noch nicht«
:   Der Port ist belegt, häufig durch Dire Wolf auf 8001. Wähle einen anderen, auch im Programm.

»Mit Port 8001 dieses Rechners verbindet sich schon ein Gerät von Paxon«
:   Dire Wolf ist als [Gerät](page:devices) eingerichtet und lauscht selbst auf diesem Port. Wähle für den Server einen anderen, zum
    Beispiel 8002.

Das Programm empfängt nichts
:   Prüfe, ob die Seite es als verbunden zeigt, und vergleiche die Portnummer. Manche Programme zählen ab 0, andere ab 1.

Das Programm sendet nicht
:   Der Funkkanal muss in Paxon bereit sein. Erscheint der Frame im Monitor, hat Paxon ihn gesendet.

Das Programm baut keine Verbindung auf
:   Verbindungen über Layer 2 von Paxon erfordern den **AGWPE-Server**. Prüfe die Portnummer und im Monitor, ob `SABM` gesendet und
    beantwortet wird.

Das Programm ist nicht erreichbar
:   Es muss sein Rufzeichen anmelden, und dieses darf nicht in Paxon eingetragen sein.

Über Hostmode-TNC oder FlexNet empfängt das Programm nur
:   Diese Geräte übernehmen nur UI-Frames mit Text, wie bei APRS, sowie Verbindungen über den **AGWPE-Server**.

Ein Funkkanal fehlt in der Liste
:   Funkkanäle von Hostmode-TNCs und FlexNet erscheinen nur bei laufendem Gerät.
