AATiS ist der Arbeitskreis Amateurfunk und Telekommunikation in der Schule. Seine Modems für Packet Radio stecken am
USB-Anschluss und brauchen keinen Treiber und keine serielle Schnittstelle.

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| AATiS AS296 | 1200, 4800 und 9600 Baud |
| AATiS AS607 | ebenso |

Andere Bausätze des AATiS sind keine Modems für dieses Gerät. Der Transceiver PR430 hat [seine eigene Seite](page:pr430).

## Was du brauchst {#needs}

- das Modem und ein USB-Kabel,
- ein Kabel zum Funkgerät. Für 4800 und 9600 Baud braucht es eine Datenbuchse, die dafür gebaut ist.

## Anlegen in Paxon {#setup}

1. Steck das Modem an und verbinde es mit dem Funkgerät.
2. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `AATiS`.
3. Lass **Modem** leer, wenn du nur eins hast. Sonst wähl es aus der Liste.
4. Wähle die **Betriebsart**, siehe die Tabelle.
5. Klicke auf **OK** und dann auf **Übernehmen**.

| Betriebsart | Wofür |
|---|---|
| `1200` | der übliche Funkkanal auf 2 m |
| `9600`, `4800` | schnelle Kanäle; das Funkgerät braucht eine Buchse für 9600 |
| `9600/1200`, `1200/9600` | für Satelliten, mit verschiedenen Geschwindigkeiten für Hin- und Rückweg |

Der Status zeigt das Modem, die Betriebsart und die Version seiner Firmware.

## Das Recht unter Linux {#linux}

Unter Linux muss dein Benutzer das Modem öffnen dürfen. Die Pakete für Debian, Fedora und Arch regeln das bei der Installation.
Hast du das `tar.gz` entpackt, kopier die Datei daraus einmal von Hand:

```
sudo cp 70-paxon-aatis.rules /etc/udev/rules.d/
```

Steck das Modem danach ab und wieder an.

## Es klappt nicht? {#trouble}

Das Modem wird nicht gefunden
:   Steck es ab und wieder an. Unter Linux fehlt vielleicht [das Recht](page:aatis#linux). Ein anderes Programm darf es nicht
    benutzen.

Ich höre andere, aber niemand hört mich
:   Prüf das Kabel zum Funkgerät und den TXDELAY. Er steht auf 25, das sind 250 Millisekunden.

Ich höre nichts
:   Dreh die Rauschsperre auf, und prüf, ob die **Betriebsart** die des Digipeaters ist.
