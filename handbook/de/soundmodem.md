Das Soundmodem moduliert und demoduliert in Software über eine Soundkarte. HDLC, Kanalzugriff und Layer 2 laufen in Paxon; ein
TNC oder ein weiteres Programm ist nicht nötig.

| Betriebsart | Modulation | Anwendung |
|---|---|---|
| 1200 Bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 Bit/s | FSK nach G3RUH | 70 cm |

::: since 4.0.4070
Auf Kurzwelle kommt [Robust Packet](page:soundmodem#robust-packet) mit 200 oder 600 Bit/s dazu. Es ersetzt AFSK mit 300 Bit/s: Ein so eingestelltes
Soundmodem läuft mit R300 weiter.
:::

## Voraussetzungen {#needs}

- *Transceiver mit USB-Soundkarte*: USB-Kabel.
- *Andere Funkgeräte*: Interface mit USB-Soundkarte und PTT-Schaltung, zum Beispiel Digirig oder SignaLink USB, mit passendem
  Kabel.

Bei 1200 Bit/s genügen Lautsprecher- und Mikrofonanschluss. 9600 Bit/s erfordern einen Datenanschluss mit direktem Zugang zu
Diskriminator und Modulator, ohne De- und Preemphase, und eine Soundkarte mit mindestens 38400 Hz Abtastrate.

![NF in beide Richtungen und PTT-Leitung](drawing:sound-card)

## Geeignete Geräte {#hardware}

| Gerät | **PTT** |
|---|---|
| Icom IC-705, IC-7300, IC-9700 | `CI-V` über das USB-Kabel |
| Yaesu FT-991A, Kenwood TS-590SG und andere mit USB-Soundkarte | `RTS` oder `DTR`, je nach Menüeinstellung des Transceivers |
| SignaLink USB | **keine** (VOX im Interface) |
| Digirig Mobile | `RTS` |
| AIOC für Handfunkgeräte von Baofeng, Quansheng und ähnliche | `CM108` |
| DRA-Serie und RA-35 von Masters Communications | `CM108` |

Die Angaben beruhen auf den Unterlagen der Hersteller; nicht jedes Gerät ist mit Paxon NT erprobt.

## Einrichten {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `Soundmodem`.
2. Wähle bei **Eingang (Aufnahme)** und **Ausgang (Wiedergabe)** die Soundkarte des Interfaces, nicht das Standardgerät des
   Systems; sonst werden auch Systemklänge ausgesendet.
3. Wähle die **Betriebsart**.
4. Wähle unter **PTT** die Sendertastung.
5. Klicke auf **OK** und dann auf **Übernehmen**.

![Die Eigenschaften des Soundmodems](scene:soundmodem)

## PTT {#ptt}

| **PTT** | Tastung |
|---|---|
| **keine** | VOX im Interface oder Funkgerät |
| `RTS`, `DTR` | Steuerleitung einer seriellen Schnittstelle, gewählt bei **PTT-Schnittstelle** |
| `CM108` | GPIO-Pin eines USB-Soundchips der CM108-Familie; üblich ist **GPIO** 3 |
| `CI-V` | CAT-Befehl an Icom-Transceiver; Adresse und Baudrate wie im Transceiver eingestellt |

CI-V ist mit dem IC-9700 erprobt.

## Empfangspegel {#receive-level}

Die Seite **Empfang** der Eigenschaften zeigt Pegel und Statistik des laufenden Demodulators:

![Der Empfang ist gut eingepegelt](scene:soundmodem-reception)

**Aussteuerung** beurteilt den Pegel (»zu leise«, »gut«, »übersteuert«); darunter steht, ob der Kanal frei oder belegt ist und wie viele
Frames empfangen, durch FEC korrigiert und beschädigt wurden. Die Geräteliste zeigt das in Kurzform.

1. Öffne die Rauschsperre vollständig. Die DCD gewinnt Paxon aus dem Demodulator, nicht aus der Rauschsperre.
2. Stell den Aufnahmepegel so ein, dass **Letzter Frame** -20 bis -6 dB zeigt und **Aussteuerung** »gut«.

Wächst **Frames beschädigt** im Verhältnis zu **Frames empfangen** stark an, ist der Eingang übersteuert, der Pegel zu niedrig
oder das Signal zu schwach.

## Wasserfall {#waterfall}

::: since 4.0.4070
**Ansicht › Wasserfall** zeigt das Spektrum der Aufnahme über die Zeit, zehn Zeilen je Sekunde, die neueste oben:

![Pakete von drei Stationen, die mittlere liegt 90 Hz zu hoch](scene:waterfall)

Die gestrichelten Linien markieren den Platz des Signals: bei Robust Packet die beiden äußeren Träger (1290 und 1710 Hz), bei AFSK
die beiden Töne. Stell den Transceiver so ein, dass die Pakete der Gegenstation dazwischen liegen. Bei 9600 Bit/s gibt es keine Linien.

Die Farben richten sich nach dem Rauschen. Ist der obere Teil des Spektrums durchgehend dunkel, begrenzt das Filter des Transceivers.
:::

::: since 4.0.4071
Eigene Aussendungen, auch die Testsignale, erscheinen auf gleichmäßig dunklem Grund wie eine starke Station, unabhängig vom Sendepegel:
Paxon zeigt, was es an die Soundkarte gibt, nicht das Signal des Senders. Bei **Vollduplex** läuft stattdessen die Aufnahme weiter.
:::

## Robust Packet {#robust-packet}

::: since 4.0.4070
Robust Packet (RPR) von SCS überträgt AX.25 auf Kurzwelle in Paketen mit eigener Fehlerkorrektur: acht Träger mit je 50 Bd zwischen 1290 und
1710 Hz, Faltungscode und Interleaver über das ganze Paket. Paxon dekodiert schwache Pakete iterativ (Turbo) und verfolgt dabei die Phase
jedes Trägers über alle Symbole. Bei Rauschen genügen so etwa −8,5 dB Störabstand (in 3 kHz) für R300 und −3 dB für R600. Layer 2 bleibt
AX.25.

| **Betriebsart** | Netto | Baken, APRS und andere UI-Frames |
|---|---|---|
| `Robust Packet R300` | 200 Bit/s | gehen mit R300 |
| `Robust Packet R600` | 600 Bit/s | gehen mit R600 |

- Empfangen werden stets beide Geschwindigkeiten.
- Verbindungen beginnen mit R300. Danach empfiehlt jede Station der anderen in jedem Paket die Geschwindigkeit, die ihr Empfang zulässt;
  bleibt eine Antwort aus, geht es mit R300 weiter. Bei Rauschen empfiehlt Paxon R600 ab etwa −1 dB Störabstand.
- Frames einer Verbindung teilen sich ein Paket: bis zu acht, bei R300 höchstens 300 Bytes, bei R600 560.
- **Fehlerkorrektur** und **2200 Hz anheben** gelten hier nicht.
- Beide Stationen verwenden dasselbe Seitenband, üblich ist USB. Die Mitte des Signals liegt 1500 Hz über der Trägerfrequenz im Display;
  der Empfänger gleicht eine Ablage bis 180 Hz aus. Beim Abstimmen hilft der [Wasserfall](page:soundmodem#waterfall).
- Die mittlere Leistung liegt 3,5 dB unter der Spitzenleistung (PEP): 100 W PEP sind im Mittel 45 W. Wähle den Pegel so, dass die ALC nicht
  regelt.

Ein Paket dauert bei R300 bis zu 13 Sekunden. Verringere auf der Seite [**AX.25**](page:ax25#page) **Maxframe (1-7)** auf 2
oder 3.

Das Verfahren ist auf Kurzwelle mit WinRPR als Gegenstation erprobt, mit Modems von SCS noch nicht.
:::

## Sendepegel und Hub {#transmit-level}

Der Sendepegel bestimmt bei FM den Hub. Richtwerte sind 3 bis 3,5 kHz bei AFSK mit 1200 Bit/s im 25-kHz-Raster und rund 3 kHz bei
9600 Bit/s; im 12,5-kHz-Raster entsprechend weniger. Zu großer Hub führt zu Begrenzung im Modulator und Verzerrungen in der
Gegenstation.

Ohne Messmöglichkeit beginnst du mit **Sendepegel** 50 und verringerst den Pegel, bis die Gegenstation gerade noch fehlerfrei
quittiert, und gehst dann etwas darüber. Bei SSB auf Kurzwelle darf die ALC nicht ansprechen.

Kompressor, Rauschunterdrückung und Klangverbesserungen im Funkgerät und im Betriebssystem müssen ausgeschaltet sein.

::: since 4.0.4074
Ein geänderter **Sendepegel** wirkt ab **Übernehmen**, auch auf ein laufendes Testsignal und ohne bestehende Verbindungen zu trennen.
:::

## Pegel der beiden Töne {#emphasis}

Bei 1200 Bit/s über den Mikrofonanschluss senkt das Filter mancher Funkgeräte den Ton mit 2200 Hz stärker ab als den mit 1200 Hz.
Paxon gleicht das beim Empfang selbst aus, ältere Modems wie die mit dem TCM3105 dekodieren solche Signale schlecht.
**2200 Hz anheben** wirkt dem beim Senden entgegen, um -12 bis 12 dB; ein negativer Wert senkt 2200 Hz ab. Der lautere der beiden Töne
behält den **Sendepegel**, der andere wird leiser.

1. Sende mit **Kalibrieren** nacheinander `Mark` (1200 Hz) und `Space` (2200 Hz) und vergleiche den Hub.
2. Stell **2200 Hz anheben** so ein, dass er bei beiden etwa gleich ist.
3. Stell danach den **Sendepegel** neu ein.

## Testsignale {#test-signals}

**Kalibrieren** in der Geräteliste sendet das gewählte Signal eine Minute lang oder bis **Stoppen**:

- 1200 Bit/s: `Mark`, `Space` oder den Wechsel zwischen beiden,
- 9600 Bit/s: Wechselton oder Bitfehlertest. Die Bitfehler zählt eine Gegenstation mit Paxon NT auf der Seite **Empfang**.

::: since 4.0.4070
Bei Robust Packet sendet der Wechselton alle acht Träger mit derselben Aussteuerung wie bei Paketen, um die ALC einzustellen.
:::

## Weitere Parameter {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Fehlerkorrektur** | FEC der gesendeten Frames. **keine**: reines AX.25. `FX.25`: Reed-Solomon-Prüfbytes, die ältere Empfänger ignorieren. `IL2P`: nur von IL2P-Stationen dekodierbar, mit oder ohne CRC. Empfangen werden stets alle drei. |
| **Kanal** | linker oder rechter Kanal der Soundkarte |
| **TXDELAY** | Vorlauf vom Tasten bis zum ersten Frame in Einheiten von 10 ms; 30 sind 300 ms |
| **Persistenz**, **Slottime** | Kanalzugriff nach p-Persistenz; Slottime in Einheiten von 10 ms |

## Mehrere Soundmodems an einer Soundkarte {#shared}

*Zwei Funkgeräte*
:   Eines am linken, eines am rechten **Kanal**, jedes mit eigener PTT, zum Beispiel `RTS` und `DTR` derselben seriellen Schnittstelle.

*1200 und 9600 Bit/s an einem Funkgerät*
:   Wähle bei beiden dieselben Audiogeräte, Kanäle und dieselbe PTT. Sie warten dann aufeinander; während das eine sendet, sendet und
    empfängt das andere nicht.

## Fehlersuche {#trouble}

»Audiogerät … nicht gefunden«
:   Das Interface fehlt oder hat nach dem Umstecken einen anderen Namen. Wähle es neu.

Kein Empfangspegel
:   Falscher Eingang, oder das Betriebssystem verweigert den Zugriff auf das Mikrofon. Die Berechtigung steht unter macOS in
    »Datenschutz & Sicherheit«, unter Windows in »Datenschutz und Sicherheit«.

Der Sender wird nicht getastet
:   Prüfe die Art der **PTT** und die Schnittstelle. Unter Linux erfordert `CM108` Schreibrecht auf `/dev/hidraw*`, eine serielle
    Schnittstelle die Gruppe [`dialout`](page:devices#serial-ports).

Der Sender tastet, die Gegenstation antwortet nicht
:   Meist ist der Hub zu groß oder der TXDELAY zu kurz. Verringere den **Sendepegel** und erhöhe den **TXDELAY**.
