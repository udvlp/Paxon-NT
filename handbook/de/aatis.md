Die USB-Modems des Arbeitskreises Amateurfunk und Telekommunikation in der Schule (AATiS) arbeiten als HID-Geräte, ohne Treiber und
ohne serielle Schnittstelle. Layer 2 und Kanalzugriff laufen in Paxon.

## Geeignete Geräte {#hardware}

| Gerät | Betriebsarten |
|---|---|
| AATiS AS296 | 1200 Baud AFSK, 4800 und 9600 Baud FSK |
| AATiS AS607 | wie AS296 |

Der Transceiver PR430 hat eine [eigene Geräteart](page:pr430).

## Voraussetzungen {#needs}

- Modem mit USB-Kabel,
- Anschluss an das Funkgerät; für 4800 und 9600 Baud ein Datenanschluss mit direktem Zugang zu Diskriminator und Modulator.

## Einrichten {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `AATiS`.
2. **Modem** bleibt bei einem einzelnen Modem leer, sonst wähle es aus der Liste.
3. Wähle die **Betriebsart**.
4. Klicke auf **OK** und dann auf **Übernehmen**.

| Betriebsart | Anwendung |
|---|---|
| `1200` | AFSK, üblich auf 2 m |
| `9600`, `4800` | FSK, üblich auf 70 cm |
| `9600/1200`, `1200/9600` | Satellitenbetrieb mit verschiedenen Datenraten für Uplink und Downlink |

Der Status nennt Modem, Betriebsart und Firmwareversion.

## Berechtigung unter Linux {#linux}

Der Zugriff auf das HID-Gerät erfordert eine udev-Regel. Die Pakete für Debian, Fedora und Arch installieren sie; beim `tar.gz` ist
sie von Hand zu kopieren, danach das Modem neu anzustecken:

```
sudo cp 70-paxon-aatis.rules /etc/udev/rules.d/
```

## Fehlersuche {#trouble}

Das Modem wird nicht gefunden
:   Steck es neu an. Unter Linux prüfe die [Berechtigung](page:aatis#linux). Ein anderes Programm darf das Modem nicht geöffnet
    haben.

Die Gegenstation antwortet nicht
:   Prüfe PTT-Leitung, Hub und TXDELAY; vorgegeben sind 25, also 250 ms.

Kein Empfang
:   Öffne die Rauschsperre und prüfe die **Betriebsart**.
