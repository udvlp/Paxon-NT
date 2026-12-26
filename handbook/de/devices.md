Ein *Gerät* ist ein Weg nach draußen: Soundkarte, TNC oder eine Verbindung übers Netz. Hier steht, was für alle gilt. Welches zu
dir passt, sagt dir [Welches Gerät brauche ich?](page:choose-device)

![Die Geräteliste: zwei Geräte sind bereit, eins hat einen Fehler](scene:devices)

## Ein Gerät hinzufügen {#add}

1. Wähle **Extras › Einstellungen › Geräte** und klicke auf **Hinzufügen**.
2. Wähle die Art des Geräts und bestätige. Seine Eigenschaften öffnen sich.
3. Trag ein, was auf seiner Seite im Handbuch steht, und klicke auf **OK**.
4. Klicke auf **Übernehmen**. Jetzt erst öffnet Paxon das Gerät, und in der Spalte **Status** steht das Ergebnis.

**Eigenschaften** oder ein Doppelklick öffnet die Angaben wieder. Nimmst du das Häkchen vor einem Gerät weg, bleibt es
eingetragen, ist aber aus.

## Der Status {#status}

| Status | Bedeutung |
|---|---|
| **Bereit** | alles in Ordnung |
| **Fehler** | dahinter steht der Grund, siehe [Wenn etwas nicht geht](page:help#devices) |
| **Deaktiviert** | das Häkchen fehlt |
| **Inaktiv** | neu eingetragen, aber noch nicht mit **Übernehmen** geöffnet |

Dasselbe in Kurzform zeigt das Antennensymbol rechts in der Menüzeile: ein grüner Punkt, wenn alle bereit sind. Ein Klick
darauf führt hierher.

»Bereit« heißt, dass Paxon das Gerät öffnen konnte. Ob dich jemand hört, zeigt erst der [Monitor](page:monitor).

## Reihenfolge {#order}

Mit den Pfeilknöpfen unter der Liste verschiebst du ein Gerät. In dieser Reihenfolge stehen die Geräte im Dialog
**Verbinden**, und im Monitor beginnt jede Zeile mit der Nummer des Geräts: `0` ist das erste.

## Mehrere Geräte {#several}

Bis zu 32 Geräte laufen zugleich. Einige dürfen sich sogar etwas teilen:

- mehrere AXUDP-Geräte denselben UDP-Port, jedes für eine andere Gegenstation,
- mehrere KISS-Geräte dieselbe serielle Schnittstelle, jedes mit eigenem **KISS-Port**,
- mehrere Soundmodems dieselbe Soundkarte, etwa links und rechts ein Funkgerät.

Zwei Programme können eine serielle Schnittstelle dagegen nicht zugleich benutzen. Beende das andere vorher.

## Wie heißt meine serielle Schnittstelle? {#serial-ports}

Paxon bietet die vorhandenen in der Liste an. Steck den Adapter einmal ab und wieder an: Der Name, der verschwindet und
wiederkommt, ist es.

| System | Beispiel |
|---|---|
| Windows | `COM3` |
| macOS | `/dev/cu.usbserial-1420` |
| Linux | `/dev/ttyUSB0`, `/dev/ttyACM0` |

Unter Linux darf ein normaler Benutzer sie oft nicht öffnen. Dieser Befehl erlaubt es unter Debian, Ubuntu und Fedora; melde
dich danach neu an:

```
sudo usermod -aG dialout $USER
```

Unter Arch Linux heißt die Gruppe `uucp`.

## Die Seite »AX.25« {#ax25}

Fast jedes Gerät hat eine zweite Seite **AX.25** mit Zeiten und Zählern. Die Vorgaben taugen für Funk und
Internet. Was jeder Wert bewirkt und wann eine Änderung hilft, steht unter [AX.25 und Link-Inspektor](page:ax25).

## Kalibrieren {#calibrate}

Manche TNCs senden auf Wunsch ein Testsignal, mit dem du den Hub am Funkgerät einstellst. Wähl das Gerät und klicke auf
**Kalibrieren**. Nach einer Minute hört es von selbst auf, mit **Stoppen** früher.

Der Knopf ist grau, wenn das gewählte Gerät nicht läuft oder das nicht kann. Es geht mit
[6PACK](page:sixpack#calibrate), SRP und dem PR430. Beim Soundmodem wählst du nach dem Klick das [Testsignal](page:soundmodem#test-signals).

## Entfernen {#remove}

Wähl das Gerät und klicke auf **Entfernen**. Verbindungen darüber enden mit **Übernehmen**.
