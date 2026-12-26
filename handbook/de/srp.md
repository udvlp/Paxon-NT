SRP ist der *serielle Ring* von DL1GJI, den (X)NET unter dem Namen SRPM kennt: Mehrere TNCs mit zusammen bis zu 16 Funkkanälen
hängen an einer einzigen seriellen Schnittstelle. Das ist etwas für Digipeater. Hast du einen einzelnen TNC, nimm
[KISS](page:kiss).

SRP ist nach Mitschnitten gebaut und noch mit keinem echten TNC erprobt. Schreib uns, ob es bei dir geht.

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| TNC2, zum Beispiel TNC2C und TNC2H | mit TRKISS im EPROM; ohne Umbau höchstens 19200 Baud |
| TNC3, zum Beispiel TNC3S | mit TRKISS; jedes Modem ist ein eigener Funkkanal |
| SCS PTC-IIpro und DR-7800 | mit der Vorlage umschalten, siehe unten |

## Was du brauchst {#needs}

- die TNCs, alle auf dieselbe Baudrate eingestellt,
- die Kabel für den Ring: Der Rechner sendet an den ersten, jeder TNC an den nächsten, der letzte zurück an den Rechner,
- eine serielle Schnittstelle oder einen USB-Adapter.

## Anlegen in Paxon {#setup}

1. Verbinde die TNCs zum Ring, wie es ihr Handbuch zeigt.
2. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `SRP`.
3. Wähle **Schnittstelle** und **Baudrate**. Voreingestellt ist 19200.
4. Trag den **Ringport** ein. Die Funkkanäle zählen von 0 an in der Reihenfolge, in der sie im Ring hängen.
5. Leg für jeden weiteren Funkkanal ein eigenes Gerät an derselben Schnittstelle an und klicke auf **Übernehmen**.

Muss ein TNC erst umgeschaltet werden, etwa einer von SCS, geh auf die Seite **KISS-Modus**, wähl die **Vorlage** und klicke
auf **Eintragen**. TNCs mit TRKISS brauchen das nicht.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Ringport** | der Funkkanal im Ring, ab 0 |
| **TXDELAY**, **Persistenz**, **Slottime**, **TXTAIL** | bekommt der TNC von Paxon, für jeden Funkkanal eigene |

## Es klappt nicht? {#trouble}

»Port … fehlt im Ring«
:   Die Zahl in der Klammer sagt, wie viele Funkkanäle der Ring hat. Der **Ringport** zählt von 0 an.

»TNC antwortet nicht«
:   Ein TNC im Ring hat keinen Strom, das Kabel ist offen, oder die Baudrate stimmt nicht bei allen.
