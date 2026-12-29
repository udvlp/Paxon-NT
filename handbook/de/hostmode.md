Im WA8DED-Hostmode läuft Layer 2 im TNC: Er baut Verbindungen auf, quittiert und wiederholt. Paxon tauscht mit ihm nur Befehle und
Nutzdaten aus.

## Hostmode, 6PACK oder KISS {#or-kiss}

| | Hostmode | [6PACK](page:sixpack), [KISS](page:kiss) |
|---|---|---|
| Layer 2 | im TNC | in Paxon |
| gleichzeitige Verbindungen | durch die Kanäle des TNC begrenzt | durch die Kanäle in Paxon begrenzt |
| AX.25-Parameter, AX.25 2.2 | nach Firmware, über deren Befehle | Seite [**AX.25**](page:ax25) des Geräts |
| [Link-Inspektor](page:ax25#inspector) | eingeschränkt | vollständig |

6PACK ist vorzuziehen, sonst KISS. »The Firmware« beherrscht Hostmode und KISS; 6PACK benötigt eine [eigene
Firmware](page:sixpack#hardware).

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| TNC2, zum Beispiel TNC2C und TNC2H | mit »The Firmware« oder WA8DED-Firmware im EPROM |
| TNC3, zum Beispiel TNC3S | Hostmode in der Originalfirmware |
| DR-9400, DR-7x00, PTC-II (SCS) | eigene Geräteart `SCS PACTOR/PR`, siehe [PACTOR mit SCS-Modems](page:pactor) |
| SCS Tracker und DSP TNC | über USB als serielle Schnittstelle |

Die Angaben beruhen auf den Unterlagen der Hersteller; nicht jedes Gerät ist mit Paxon NT erprobt.

Nicht geeignet sind TNCs mit herstellereigenem Host-Mode wie Kantronics KPC-3 und KAM oder AEA PK-232. Betreib sie mit
[KISS](page:kiss).

## Voraussetzungen {#needs}

- TNC mit WA8DED-Hostmode; TAPR-Firmware im TNC2 unterstützt ihn nicht,
- serielle Schnittstelle oder USB-Adapter,
- die Terminalbaudrate des TNC, üblich sind 9600 oder 38400.

## Einrichten {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `Hostmode`.
2. Wähle [**Anschluss**](page:devices#serial-ports) und **Baudrate**; vorgegeben sind 38400 Baud.
3. Klicke auf **OK** und dann auf **Übernehmen**.

Paxon schaltet den TNC in den Hostmode und setzt auf seinen Kanälen die eigenen Rufzeichen. Der Status wechselt von »Schalte in
Hostmode« zu **Bereit**.

## Initialisierung {#init}

**Initialisierung** enthält Befehle, die beim Öffnen gesendet werden, **Deinitialisierung** die beim Schließen; ein Befehl je Zeile,
ohne führendes `Esc`. Beispiele für »The Firmware«:

| Zeile | Bedeutung |
|---|---|
| `T 25` | TXDELAY 250 ms |
| `P 63` | Persistenz |
| `W 10` | Slottime 100 ms |
| `O 4` | Maxframe 4 |

Befehle mit den Anfangsbuchstaben `C`, `D`, `I`, `M`, `Q` und `Y` übergeht Paxon, da es Verbindungen, Rufzeichen, Monitor und
Kanalzahl selbst verwaltet. Die Antworten des TNC stehen im Monitor.

## Prüfen {#check}

Der [Monitor](page:monitor) zeigt nur, was der TNC im Hostmode meldet. Frames mit anderem Layer 3 als Text fehlen je nach Firmware.

## Fehlersuche {#trouble}

»TNC antwortet nicht«
:   Prüfe Versorgung, Kabel und Baudrate; beim TNC2 wird sie mit DIP-Schaltern eingestellt.

»Schalte in Hostmode« bleibt stehen
:   Die Firmware kennt den Hostmode nicht, oder der TNC ist noch im KISS-Modus. Schalte ihn aus und wieder ein, oder betreib ihn
    als [KISS](page:kiss)-Gerät.

Ankommende Verbindungen werden trotz freier Kanäle in Paxon abgewiesen
:   Die Kanäle des TNC sind belegt; ältere Firmware hat oft nur vier.
