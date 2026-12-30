Wer Paxon nur auf einem Rechner nutzt, benötigt diesen Teil nicht.

Paxon besteht aus zwei Programmen: Der *Core* (`paxon-core`) bedient Geräte und Verbindungen, das *Fenster* (`paxon`) zeigt sie an und
nimmt Eingaben entgegen. Auf einem einzelnen Rechner startet das Fenster den Core selbst. Im abgesetzten Betrieb läuft der Core auf dem
*Funkrechner*, das Fenster auf einem anderen Rechner, in diesem Teil dem *Laptop*.

![Der Core auf dem Funkrechner, das Fenster auf dem Laptop](drawing:remote)

## Verteilung {#where}

| Funktion | Ort |
|---|---|
| Geräte, Soundkarte und PTT des Soundmodems | Funkrechner |
| Rufzeichen, Kanäle, Texte, Baken, Fernsteuerbefehle | Funkrechner |
| Verbindungen, Text der Konsolen, Monitor | Funkrechner |
| Stationsdatenbank, Passwörter, Prüfung von PGP-Signaturen | Funkrechner |
| Empfangsordner und unvollständige Dateien | Funkrechner |
| KISS- und AGWPE-Server | Funkrechner |
| Aussehen, Sprache der Oberfläche, Fensterpositionen | Laptop |
| Klänge und Benachrichtigungen | Laptop |
| Eingabebereiche, je Funkrechner getrennt | Laptop |
| Private PGP-Schlüssel, Signieren | Laptop |
| Aufzeichnung des Monitors für Wireshark | Laptop |

Die Dialoge sind dieselben wie im lokalen Betrieb. **Extras › Einstellungen** ändert also die Einstellungen des Funkrechners,
ausgenommen Aussehen, Klänge und Benachrichtigungen.

## Wege zum Funkrechner {#ways}

| Situation | Seite |
|---|---|
| Beide Rechner im selben Netz oder über VPN oder HAMNET direkt erreichbar | [Im lokalen Netz](page:lan) |
| Funkrechner hinter NAT, keine Portfreigabe | [Über das Relay](page:relay) |
| Rechner ohne installiertes Paxon, nur mit einem Browser | [Das Fenster im Browser](page:browser) |
| Funkrechner ohne grafische Oberfläche | [Server und Raspberry Pi](page:server) |
| Relay in eigener Verwaltung | [Eigenes Relay](page:own-relay) |

LAN und Relay schließen sich nicht aus: Ein Zugang mit Adresse und Relay verwendet die Adresse, wenn sie erreichbar ist, sonst das
Relay.

## Voraussetzungen {#needs}

- Paxon NT auf beiden Rechnern, möglichst in derselben Version. Zu Abweichungen siehe [Versionen](page:manage-access#versions).
- Der Core läuft auf dem Funkrechner, auch wenn dort niemand angemeldet ist oder kein Fenster offen steht. Die Betriebsart legt
  [Betrieb ohne Fenster](page:without-window) fest.
- Ein eigener Schlüssel für jeden zugreifenden Rechner.

Linux, macOS und Windows lassen sich beliebig kombinieren.

## Sicherheit {#security}

In der Voreinstellung ist der Core nur vom eigenen Rechner aus erreichbar. Freigegeben wird er im Dialog
**Für andere Rechner freigeben**.

- Jede Verbindung ist mit dem Schlüssel des Rechners Ende-zu-Ende verschlüsselt, auch im LAN und über das Relay.
- Nach fünf Fehlversuchen weist der Core die betreffende Adresse eine Minute lang ab.
- Ein gesperrter Schlüssel verliert seine Gültigkeit sofort.

::: warning
Ein Schlüssel gewährt vollen Zugriff: Senden unter deinem Rufzeichen, alle Einstellungen und das Lesen jeder Datei, auf die der Core
zugreifen kann, ausgenommen Schlüsseldateien. Eingeschränkte Zugänge gibt es nicht.
:::
