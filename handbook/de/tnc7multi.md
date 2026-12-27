::: since 4.0.4062
Der TNC7multi von IfD Güttner spricht in der Stellung für FlexNet ein eigenes Protokoll. Paxon führt darin Layer 2 und den Kanalzugriff und
stellt das Modem des TNC ein, ohne den Treiber `TncLink.dll` und auf jedem System.
:::

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| TNC7multi | 1200 Baud AFSK und 9600 Baud FSK, mit Zusatzmodem bis 115200 Baud; USB und RS232 |

Die Geräteart ist nach dem Treiber des Herstellers erstellt und noch nicht am Gerät erprobt; Rückmeldungen sind willkommen. In den
Stellungen `1k2`, `9k6` und `3` bis `7` arbeitet der TNC7multi mit [KISS](page:kiss) und der KISS-Prüfsumme SMACK, in Stellung `2` im
[Hostmode](page:hostmode).

## Voraussetzungen {#needs}

- Schalter des TNC in Stellung `1`,
- USB-Kabel oder serielle Schnittstelle,
- über 9600 Baud ein Zusatzmodem und TOS 1.16 oder neuer.

## Einrichten {#setup}

![Die Eigenschaften eines TNC7multi](scene:tnc7multi)

1. Stell den Schalter des TNC auf `1`.
2. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `TNC7multi`.
3. Wähle [**Schnittstelle**](page:devices#serial-ports) und **Baudrate**, siehe unten.
4. Wähle die **Funkrate (Bit/s)** und trag die **Modulation (mVss)** ein, die dein Transceiver braucht.
5. Klicke auf **OK** und dann auf **Übernehmen**.

| Anschluss | Baudrate ab Werk |
|---|---|
| USB, TOS 1.22 | 460800 |
| USB, ältere TOS | 115200 |
| RS232 | 38400 |

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Baudrate** | zwischen Rechner und TNC; mindestens das Vierfache der Funkrate |
| **Funkrate (Bit/s)** | 1200 ist AFSK, 9600 FSK; höhere Raten erfordern das Zusatzmodem |
| **Modulation (mVss)** | Ausgangsspannung des Modems, 100 bis 2200 mV; sie bestimmt den Hub |
| **TxFIR (0-15)** | Nummer des Sendefilters; vorgegeben ist 0 |
| **TXDELAY** | Vorlauf nach dem Tasten in Einheiten von 10 ms, höchstens 51 |
| **RxMuteD (ms)** | schaltet den Empfänger nach dem Senden stumm; ein höherer Wert hilft, wenn der Transceiver nach dem Umschalten Störungen liefert |
| **Vollduplex** | sendet, ohne auf einen freien Kanal zu warten |

Paxon überträgt die Einstellungen beim Öffnen und erneut, sobald der TNC sie nach dem Einschalten nicht mehr hat. Die LED CON leuchtet beim
Empfang, STA beim Senden.

## Fehlersuche {#trouble}

»TNC antwortet nicht«
:   Der Schalter steht nicht auf `1`, oder die **Baudrate** ist nicht die des Anschlusses.

»Fehler« mit dem Namen der Schnittstelle
:   Die Schnittstelle fehlt, ist durch ein anderes Programm belegt, oder unter Linux fehlt die
    [Berechtigung](page:devices#serial-ports).

Der Transceiver sendet nicht, obwohl die LED PTT leuchtet
:   Prüfe die PTT-Leitung und verringere die Modulation; bei zu hoher Spannung senden manche Transceiver nicht.
