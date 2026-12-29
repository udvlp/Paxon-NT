SRP (Serial Ring Protocol von DL1GJI, in (X)NET als SRPM bezeichnet) betreibt mehrere TNCs mit zusammen bis zu 16 Funkports im Ring an
einer seriellen Schnittstelle. Der Kanalzugriff liegt in den TNCs, Layer 2 in Paxon. Für einen einzelnen TNC sind
[6PACK](page:sixpack) oder [KISS](page:kiss) die einfachere Wahl.

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| TNC2, zum Beispiel TNC2C und TNC2H | mit TRKISS im EPROM; ohne Umbau höchstens 19200 Baud |
| TNC3, zum Beispiel TNC3S | mit TRKISS; je Modem ein Funkport |
| SCS PTC-IIpro und DR-7800 | Umschaltung mit einer Vorlage, siehe unten |

## Voraussetzungen {#needs}

- gleiche Baudrate bei allen TNCs,
- Ringverkabelung: TXD des Rechners an RXD des ersten TNC, dessen TXD an den nächsten, der letzte zurück an den Rechner,
- serielle Schnittstelle oder USB-Adapter.

## Einrichten {#setup}

1. Verkabele die TNCs nach ihrem Handbuch zum Ring.
2. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `SRP`.
3. Wähle **Schnittstelle** und **Baudrate**; vorgegeben sind 19200 Baud.
4. Trag den **Ringport** ein. Die Funkports sind in der Reihenfolge des Rings ab 0 nummeriert.
5. Leg für jeden weiteren Funkport ein Gerät an derselben Schnittstelle an, auch für den zweiten Port eines TNC3, und klicke auf
   **Übernehmen**. Baudrate und RTS/CTS-Handshake sind für alle Geräte an einer Schnittstelle gleich.

TNCs von SCS müssen erst umgeschaltet werden: Wähle auf der Seite **KISS-Modus** die **Vorlage** und klicke auf **Eintragen**, nur bei
einem der Geräte des Rings. Paxon sendet die Zeilen, solange der Ring nicht antwortet; das zuletzt geschlossene Gerät verlässt den Modus
wieder. Für TNCs mit TRKISS entfällt das.

Sobald die TNCs sie melden, nennt der Status Version und Modem-Baudrate.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Ringport** | Funkport im Ring, ab 0 |
| **TXDELAY**, **Persistenz**, **Slottime**, **TXTAIL** | werden je Funkport an den TNC übertragen |

## Fehlersuche {#trouble}

»Port … fehlt im Ring«
:   Die Zahl in Klammern nennt die vorhandenen Funkports. Die Zählung beginnt bei 0.

»TNC antwortet nicht«
:   Der Ring ist unterbrochen: Prüfe Versorgung und Verkabelung aller TNCs und ihre Baudraten.

»… von einem anderen Gerät mit anderen Einstellungen belegt«
:   Geräte an derselben Schnittstelle haben verschiedene Baudraten oder unterschiedlichen RTS/CTS-Handshake.
