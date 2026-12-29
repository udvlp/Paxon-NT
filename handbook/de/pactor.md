::: since 4.0.4068
Ein PACTOR-Modem von SCS bringt Paxon auf Kurzwelle: PACTOR und Packet sind zwei Funkkanäle eines Geräts. Paxon erkennt den Typ des Modems
selbst und erreicht es über die serielle Schnittstelle, USB oder das Netzwerk.
:::

## Geeignete Geräte {#hardware}

| Gerät | Funkkanäle |
|---|---|
| DR-9400 | `DR-9400 Packet` und `DR-9400 PACTOR`; auch über das Netzwerk |
| DR-7000, DR-7400, DR-7800 | ein Packet- und ein PACTOR-Port |
| PTC-II, PTC-IIpro, PTC-IIe, PTC-IIex, PTC-IIusb | PACTOR und die Packet-Ports der eingebauten Modems |

Die Angaben beruhen auf den Unterlagen des Herstellers; die DR-Modems sind mit Paxon NT noch nicht erprobt. Tracker und DSP TNC haben kein
PACTOR, für sie gibt es [KISS](page:kiss) und [Hostmode](page:hostmode).

## Voraussetzungen {#needs}

- Modem mit WA8DED-Hostmode in der Firmware, bei SCS ab Werk,
- serielle Schnittstelle, USB oder beim DR-9400 eine Netzwerkverbindung,
- die Baudrate, auf die das Modem eingestellt ist.

## Einrichten {#setup}

![Die Eigenschaften eines PACTOR-Modems](scene:pactor)

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `SCS PACTOR/PR`.
2. Wähle unter **Anschluss** die [Schnittstelle](page:devices#serial-ports), oder trag die Adresse des DR-9400 mit dem Port 3000 ein, zum
   Beispiel `pxdragon-lan:3000`, über WLAN `pxdragon-wlan:3000`.
3. Wähle bei serieller Verbindung die **Baudrate**; vorgegeben sind 38400 Baud.
4. Klicke auf **OK** und dann auf **Übernehmen**.

Ist das Modem **Bereit**, nennt der Dialog seine Funkkanäle mit dem erkannten Typ. Ein schon als `Hostmode` eingerichtetes Modem läuft
unverändert weiter; auch nach dem Wechsel zu `SCS PACTOR/PR` bleiben die Kennungen seiner Funkkanäle gleich.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Modulation (Packet)** | `R300` und `R600` sind Robust Packet auf Kurzwelle, `1200` AFSK, `9600` FSK; **unverändert** lässt die Einstellung des Modems |
| **TXDELAY (Packet, ms)** | Vorlauf nach dem Tasten, bis 30000 ms; 0 lässt die Einstellung des Modems |
| **Verbindungen anderer Stationen in PACTOR mitlesen** | Listen Mode auf dem PACTOR-Kanal |
| **Initialisierung**, **Deinitialisierung** | weitere Befehle im Hostmode, siehe [Hostmode-TNC](page:hostmode#init) |

Modulation und TXDELAY stellt Paxon nur bei den DR-Modems ein. Beim PTC-II gehören die Befehle dafür in die **Initialisierung**. Der DR-9400
erwartet auch dort Zeiten in Millisekunden.

## Verbinden {#connect}

Wähle im Dialog **Verbinden** den Funkkanal für PACTOR oder für Packet. Während einer Verbindung in PACTOR steuern zwei Befehle die
Senderichtung:

| Befehl | Taste | Wirkung |
|---|---|---|
| **Verbindung › Pactor › ChangeOver** | `Strg+Y` | übergibt die Senderichtung, sobald alles gesendet ist |
| **Verbindung › Pactor › BreakIn** | `Strg+B` | holt die Senderichtung von der Gegenstation |

## Fehlersuche {#trouble}

»TNC antwortet nicht«
:   Prüfe Versorgung, Kabel und **Baudrate**, im Netzwerk Adresse und Port. Ein anderes Programm darf das Modem nicht belegen.

Ein anderes Programm erkennt das DR-Modem nicht mehr
:   Paxon schaltet beim Öffnen die PTC-II-Kompatibilität aus (`PTCC 0`), damit das Modem seinen Typ nennt; Programme wie AirMail benötigen
    sie. Gespeichert wird das nicht: Schalte das Modem aus und wieder ein, oder gib im Terminalmodus `PTCC 1` ein.

In PACTOR kommt keine Verbindung zustande
:   Prüfe Frequenz, Seitenband und Aussteuerung am Transceiver; Paxon stellt sie nicht ein.
