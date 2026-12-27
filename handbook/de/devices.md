Ein *Gerät* bindet einen Funkkanal oder eine Gegenstation im Netz an. Diese Seite beschreibt, was für alle Gerätearten gilt; die
Wahl der Geräteart steht unter [Geräteauswahl](page:choose-device).

![Die Geräteliste: zwei Geräte sind bereit, eins hat einen Fehler](scene:devices)

## Geräte anlegen {#add}

1. Wähle **Extras › Einstellungen › Geräte** und klicke auf **Hinzufügen** (grünes Plus unter der Liste).
2. Wähle die Geräteart.
3. Stell die Eigenschaften ein und bestätige mit **OK**.
4. Klicke auf **Übernehmen**. Erst jetzt öffnet Paxon das Gerät; das Ergebnis steht in der Spalte **Status**.

**Eigenschaften** öffnet die Einstellungen erneut. Ohne Häkchen bleibt ein Gerät eingetragen, ist aber abgeschaltet.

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

## Bezeichnung {#name}

Jedes Gerät kann in seinen Eigenschaften eine **Bezeichnung** erhalten, zum Beispiel »70 cm« oder das Rufzeichen des Digipeaters. Sie
steht in der Liste hinter dem Status und im Dialog **Verbinden** anstelle von Schnittstelle oder Adresse; bei Hostmode und PC/FlexNet
folgt sie dem Namen des Funkkanals. Eine neue Bezeichnung gilt ab **Übernehmen**, bestehende Verbindungen bleiben erhalten.

## Reihenfolge {#order}

Die Pfeilknöpfe unter der Liste ändern die Reihenfolge. Sie bestimmt die Anordnung im Dialog **Verbinden** und die Gerätenummer im Monitor,
beginnend mit `0`, sofern dem Funkkanal keine andere [Portnummer](page:paxnet-ports#numbers) gegeben ist.

## Mehrere Geräte {#several}

Möglich sind bis zu 32 Geräte. Gemeinsam nutzen können

- mehrere AXUDP-Geräte einen lokalen UDP-Port, bei verschiedenen Gegenstationen,
- mehrere KISS-, 6PACK- oder SRP-Geräte eine serielle Schnittstelle, mit verschiedener Nummer, aber gleicher Baudrate und gleichem
  RTS/CTS-Handshake,
- mehrere Soundmodems eine [Soundkarte](page:soundmodem#shared), etwa zwei Funkgeräte am linken und rechten Kanal oder 1200 und
  9600 Bit/s an einem.

Andere Programme können eine von Paxon geöffnete serielle Schnittstelle nicht gleichzeitig benutzen. Für sie stellt Paxon einen
[KISS- und einen AGWPE-Server](page:other-programs) bereit.

## Serielle Schnittstellen {#serial-ports}

Die Eigenschaften listen die vorhandenen Schnittstellen auf. Einen USB-Adapter findest du, indem du die Liste vor und nach dem
Anstecken vergleichst.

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

## Geräte entfernen {#remove}

**Entfernen** (rotes Kreuz) löscht das gewählte Gerät. Verbindungen darüber enden mit **Übernehmen**.
