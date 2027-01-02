Im KISS-Modus übernimmt der TNC Modem, HDLC und Kanalzugriff, Layer 2 läuft in Paxon. KISS beherrschen nahezu alle TNCs, auch die
in einigen Funkgeräten eingebauten.

::: since 4.0.4070
Die Geräteart heißt `KISS seriell`, bis Version 4.0.4069 hieß sie `KISS`.
:::

Gibt es für den TNC 6PACK-Firmware, ist [6PACK](page:sixpack) vorzuziehen: Damit meldet der TNC DCD und Sendezustand in Echtzeit, und
Paxon erkennt, ob er antwortet.

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| TNC2 und Nachbauten, zum Beispiel TNC2C, TNC2H, PacComm Tiny-2, MFJ-1270 | Umschaltung mit einer [Vorlage](page:kiss#kiss-mode) |
| Kantronics KPC-3, KPC-3 Plus, KPC-9612 | Umschaltung mit `INTFACE KISS` und `RESET` |
| TNC3S und TNC31S | mit KISS-Software; bei zwei Modems je ein Gerät mit eigenem **KISS-Port** |
| SCS PTC-II, Tracker und DR-7800 | Umschaltung mit `@K` |
| NinoTNC N9600A | immer im KISS-Modus, 57600 Baud über USB |
| Mobilinkd TNC3 und TNC4 | immer im KISS-Modus, über USB |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | eingebauter TNC, siehe [Kenwood](page:kiss#kenwood) |

Die Angaben beruhen auf den Unterlagen der Hersteller; nicht jedes Gerät ist mit Paxon NT erprobt.

## Voraussetzungen {#needs}

- TNC mit KISS-Modus und Anschluss an das Funkgerät,
- serielle Schnittstelle oder USB-Adapter,
- die Terminalbaudrate des TNC.

## Einrichten {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `KISS seriell`.
2. Wähle [**Schnittstelle**](page:devices#serial-ports) und **Baudrate**.
3. Startet der TNC nicht im KISS-Modus, trag auf der Seite **KISS-Modus** die Umschaltbefehle ein, siehe unten.
4. Klicke auf **OK** und dann auf **Übernehmen**.

## Umschaltung in den KISS-Modus {#kiss-mode}

Paxon kann beim Öffnen des Geräts Befehle an den Kommandointerpreter des TNC senden, und erneut, wenn der TNC in ihn zurückfällt:

![Die Seite »KISS-Modus« mit der Vorlage für einen TNC2](scene:kiss-mode)

1. Wähle eine **Vorlage**, zum Beispiel »TNC2 (TAPR)« oder »TNC2 (TheFirmware)«.
2. **Eintragen** übernimmt ihre Befehle unter **Zeilen vor dem Betrieb**. Sie lassen sich ändern und ergänzen, ein Befehl je Zeile.
3. **KISS beim Schließen verlassen** schaltet den TNC am Ende in den vorherigen Modus zurück.

## Kenwood-Funkgeräte {#kenwood}

TH-D72, TH-D74, TH-D75 und TM-D710 haben einen eingebauten TNC, der als serielle Schnittstelle erscheint.

1. Leg ein Gerät `KISS seriell` mit dieser Schnittstelle an.
2. Wähle auf der Seite **KISS-Modus** die Vorlage des Funkgeräts.
3. Stell **Datenband** und **Funkrate (Bit/s)** (1200 oder 9600) ein und klicke auf **Eintragen**.
4. Klicke auf **OK** und dann auf **Übernehmen**.

Die Frequenz stellst du am Funkgerät auf dem Datenband ein. Die Vorlagen sind nach den Handbüchern von Kenwood erstellt und noch
nicht an den Geräten erprobt; Rückmeldungen sind willkommen.

::: since 4.0.4074
Auch für den eingebauten TNC des TS-2000 gibt es eine Vorlage. Das Datenband und der TNC selbst werden am Funkgerät eingestellt:

| Menü | Einstellung |
|---|---|
| 46 | Datenband: MAIN oder SUB |
| 47 | Funkrate: 1200 oder 9600, wie in der Vorlage |
| 55 | ON schaltet den TNC ein, das Display zeigt »PKT« |
| 56 | Baudrate der Buchse COM, wie **Baudrate** in Paxon |

Solange Menü 55 auf ON steht, kann kein anderes Programm das Funkgerät über die Buchse COM steuern.
:::

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **KISS-Port** | Funkport bei TNCs mit mehreren Modems, sonst 0; je Port ein Gerät |
| **KISS-Prüfsumme** | sichert die serielle Strecke: Ein dort beschädigter Frame wird verworfen und von Layer 2 wiederholt; der TNC muss dasselbe Verfahren beherrschen (SMACK, oder RMNC wie bei FlexNet) |
| **TXDELAY** | Vorlauf nach dem Tasten in Einheiten von 10 ms; 25 sind 250 ms |
| **Parameter an TNC senden** | überträgt TXDELAY, Persistenz und Slottime an den TNC; ohne Häkchen gelten dessen eigene Werte |
| **RTS/CTS-Handshake** | Hardware-Flusssteuerung, nur wenn der TNC sie unterstützt |

::: since 4.0.4065
**TNC meldet das Sendeende (ACKMODE)** lässt den TNC jeden Frame bestätigen, sobald er ausgesendet ist. T1 läuft dann erst ab diesem
Zeitpunkt, auch wenn der TNC lange auf einen freien Kanal wartet; ohne ACKMODE schätzt Paxon ihn aus Länge und Funkrate. Der TNC muss
ACKMODE beherrschen, wie der NinoTNC. Bleiben die Bestätigungen aus, sendet Paxon wieder ohne ACKMODE. Zusammen mit einer
KISS-Prüfsumme ist er nicht möglich. Die Funktion ist noch nicht an einem TNC erprobt.
:::

## Fehlersuche {#trouble}

»Fehler« mit dem Namen der Schnittstelle
:   Die Schnittstelle fehlt, ist durch ein anderes Programm belegt, oder unter Linux fehlt die
    [Berechtigung](page:devices#serial-ports).

**Bereit**, aber kein Empfang
:   KISS kennt keine Rückmeldung, Paxon kann einen stummen TNC daher nicht erkennen. Prüfe Baudrate und KISS-Modus. Spricht die
    DCD-Anzeige des TNC nicht an, liegt es an Rauschsperre, NF-Pegel oder Kabel.

Der Sender wird nicht getastet
:   Prüfe die PTT-Leitung. Bei Dauerbelegung durch die DCD sendet der TNC nicht.
