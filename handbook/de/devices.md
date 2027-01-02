Ein *Gerät* bindet einen Funkkanal oder eine Gegenstation im Netz an. Diese Seite beschreibt, was für alle Gerätearten gilt; die
Wahl der Geräteart steht unter [Geräteauswahl](page:choose-device).

![Die Geräteliste: zwei Geräte sind bereit, eins hat einen Fehler](scene:devices)

## Geräte anlegen {#add}

1. Wähle **Extras › Einstellungen › Geräte** und klicke auf **Hinzufügen** (das Plus).
2. Wähle die Geräteart.
3. Stell die Eigenschaften ein und bestätige mit **OK**.
4. Klicke auf **Übernehmen**. Erst jetzt öffnet Paxon das Gerät; das Ergebnis steht in der Spalte **Status**.

**Eigenschaften** öffnet die Einstellungen erneut. Ohne Häkchen bleibt ein Gerät eingetragen, ist aber abgeschaltet.

::: since 4.0.4074
TXDELAY, Persistenz, Slottime, Vollduplex und die Parameter der Seite **AX.25** gelten ab **Übernehmen**, bestehende Verbindungen
bleiben erhalten. Beim Soundmodem gilt das auch für den **Sendepegel** und das Anheben von 2200 Hz. Ein AATiS-Modem und ein TNC mit IPKISS
öffnet Paxon für TXDELAY, Persistenz und Slottime neu, ihre Verbindungen enden.

Ein Feld für TXTAIL gibt es bei keinem Gerät mehr, der Nachlauf ist immer 0. Ein TNC weiß selbst, wann das letzte Bit ausgesendet ist; das
Soundmodem gibt die PTT frei, sobald die Soundkarte alles ausgegeben hat.
:::

## Status {#status}

| Status | Bedeutung |
|---|---|
| **Bereit** | Gerät geöffnet |
| **Fehler** | mit Angabe der Ursache, siehe [Fehlersuche](page:help#devices) |
| **Deaktiviert** | Häkchen nicht gesetzt |
| **Inaktiv** | neu eingetragen, noch nicht mit **Übernehmen** geöffnet |

Das Antennensymbol rechts in der Menüzeile fasst den Zustand zusammen und öffnet diese Seite.

**Bereit** bezieht sich auf die Schnittstelle zum Gerät, nicht auf die Funkstrecke. Bei KISS und AXUDP bemerkt Paxon einen
stummen Partner nicht, da beide Protokolle keine Rückmeldung vorsehen.

## Prüfen {#check}

::: since 4.0.4066
**Prüfen** zeigt, was Paxon über das gewählte Gerät feststellen kann, ohne zu senden, und aktualisiert die Angaben laufend. Unter der
Liste steht zum gewählten Punkt, was zu tun ist. Geprüft wird das Gerät, wie es zuletzt mit **Übernehmen** eingestellt wurde.

![Prüfung eines Soundmodems, dessen Aufnahme übersteuert ist](scene:port-check)

| Punkt | Geprüft wird |
|---|---|
| **Gerät** | ob Schnittstelle, Soundkarte oder Netzwerkverbindung geöffnet ist |
| **TNC** | ob der TNC antwortet; bei KISS und IPKISS erst am empfangenen Frame zu erkennen |
| **Pegel** | beim Soundmodem, ob der letzte Frame mindestens -30 dB hatte und die Aufnahme weder still noch übersteuert ist |
| **Kanal** | ob der Kanal seit mindestens 3 Minuten ohne Pause belegt ist |
| **Beschädigt** | beim Soundmodem der Anteil beschädigter Frames, höchstens 20 %; ab 20 Frames |
| **Gehört** | die Zahl der Stationen in der letzten Stunde |
| **Sendedauer** | ob Maxframe Frames zu 256 Bytes höchstens 10 s dauern, aber länger als TXDELAY |

**offen** heißt, dass sich der Punkt (noch) nicht beurteilen lässt.

Ob die PTT schaltet, melden die Geräte nicht zurück. Das zeigt die Antwort auf einen Ping: Trag eine Station ein und klicke auf
**Ping senden**. Paxon sendet dann einen TEST-Frame, siehe [Ping](page:heard-follow#ping). Hostmode-TNCs und PC/FlexNet können das nicht.
:::

## Bezeichnung {#name}

Jedes Gerät kann in seinen Eigenschaften eine **Bezeichnung** erhalten, zum Beispiel »70 cm« oder das Rufzeichen des Digipeaters. Sie
steht in der Liste hinter dem Status und im Dialog **Verbinden** anstelle von Schnittstelle oder Adresse; bei Hostmode und PC/FlexNet
folgt sie dem Namen des Funkkanals. Eine neue Bezeichnung gilt ab **Übernehmen**, bestehende Verbindungen bleiben erhalten.

## Reihenfolge {#order}

Die Pfeilknöpfe ändern die Reihenfolge. Sie bestimmt die Anordnung im Dialog **Verbinden** und die Gerätenummer im Monitor,
beginnend mit `0`, sofern dem Funkkanal keine andere [Portnummer](page:paxnet-ports#numbers) gegeben ist.

::: since 4.0.4070
Ein Gerät lässt sich auch mit der Maus an eine andere Stelle der Liste ziehen. `Esc` bricht das Ziehen ab.
:::

## Mehrere Geräte {#several}

Möglich sind bis zu 32 Geräte. Gemeinsam nutzen können

- mehrere AXUDP-Geräte einen lokalen UDP-Port, bei verschiedenen Gegenstationen,
- mehrere KISS-, 6PACK- oder SRP-Geräte eine serielle Schnittstelle, mit verschiedener Nummer, aber gleicher Baudrate und gleichem
  RTS/CTS-Handshake,
- mehrere Soundmodems eine [Soundkarte](page:soundmodem#shared), etwa zwei Funkgeräte am linken und rechten Kanal oder 1200 und
  9600 Bit/s an einem.

Andere Programme können eine von Paxon geöffnete serielle Schnittstelle nicht gleichzeitig benutzen. Für sie stellt Paxon einen
[KISS- und einen AGWPE-Server](page:other-programs) bereit.

::: since 4.0.4074
Hören zwei Geräte denselben Funkkanal, etwa ein Soundmodem und der TNC eines Handfunkgeräts, antwortet nur eines davon. Eine Verbindung
bleibt bei dem Gerät, das den Connect angenommen hat; das andere hört mit. Hört das erste die Gegenstation nicht mehr, nimmt das andere deren
dritten Connect an. Paxon erkennt den gemeinsamen Kanal daran, dass beide dieselben Frames empfangen; einzustellen ist nichts. Ausgenommen sind
Geräte mit eigenem Layer 2 (Hostmode, FlexNet), da sie selbst antworten.
:::

## Serielle Schnittstellen {#serial-ports}

Die Eigenschaften listen die vorhandenen Schnittstellen auf. Einen USB-Adapter findest du, indem du die Liste vor und nach dem
Anstecken vergleichst.

::: since 4.0.4074
Ein Gerät, das du bei offenen Eigenschaften ansteckst, erscheint nach wenigen Sekunden von selbst in der Liste, auch Soundkarten, Soundchips für die PTT
und die Modems von AATiS.
:::

| System | Beispiel |
|---|---|
| Linux | `/dev/ttyUSB0`, `/dev/ttyACM0` |
| macOS | `/dev/cu.usbserial-1420` |
| Windows | `COM3` |

Unter Linux muss der Benutzer in der Gruppe `dialout` sein (Arch Linux: `uucp`). Die Änderung gilt ab der nächsten Anmeldung:

```
sudo usermod -aG dialout $USER
```

## AX.25-Parameter {#ax25}

Bei Geräten, deren Layer 2 in Paxon läuft, enthalten die Eigenschaften die Seite **AX.25**. Die Parameter und ihre Wirkung
beschreibt [AX.25 und Link-Inspektor](page:ax25).

## Kalibrieren {#calibrate}

**Kalibrieren** sendet eine Minute lang oder bis **Stoppen** ein Testsignal zum Einstellen des Hubs. Verfügbar ist es bei
[6PACK](page:sixpack#calibrate), SRP und PR430, wenn das Gerät läuft. Beim Soundmodem ist das
[Testsignal](page:soundmodem#test-signals) wählbar.

## Erweiterungen {#extensions}

::: since 4.0.4067
Eine *Erweiterung* bringt ein zusätzliches Modem mit, das nicht zu Paxon gehört. Sie besteht aus einem Ordner mit einem Programm für
jedes Betriebssystem:

1. Leg im [Ordner der Einstellungen](page:reference#files) den Ordner `extensions` an, falls es ihn noch nicht gibt.
2. Kopiere den Ordner der Erweiterung hinein und öffne **Extras › Einstellungen** neu.
3. Die Erweiterung steht jetzt mit ihrem Namen unter **Hinzufügen**. Ihre eigenen Einstellungen stehen auf der ersten Seite der
   Eigenschaften.

Das Programm läuft mit den Rechten von Paxon. Nimm nur Erweiterungen, deren Herkunft du vertraust.

Eine [Sicherung](page:backup) enthält keine Erweiterungen.
:::

## Geräte entfernen {#remove}

**Entfernen** (das Kreuz) löscht das gewählte Gerät. Verbindungen darüber enden mit **Übernehmen**.
