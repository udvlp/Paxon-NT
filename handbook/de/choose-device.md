Ein *Gerät* ist in Paxon ein Zugang zu einem Funkkanal oder zu einer Gegenstation im Netz: Soundkarte, TNC, Funkmodem, ein
anderes Programm oder eine IP-Strecke. Jede Geräteart hat eine eigene Seite mit Voraussetzungen, geeigneter Hardware und
Parametern.

## Übliche Konfigurationen {#easy}

*Transceiver ohne TNC*
:   [Soundmodem](page:soundmodem). Bei Transceivern mit USB-Soundkarte genügt das USB-Kabel, sonst ist ein Interface mit
    PTT-Steuerung nötig.

*Vorhandener TNC*
:   [KISS](page:kiss), sofern der TNC es beherrscht. Layer 2 läuft dann in Paxon.

*Kein Digipeater in Funkreichweite*
:   [AXUDP](page:axudp) über Internet oder HAMNET. Der Betreiber des Digipeaters muss die Strecke bei sich eintragen.

## Hardware und Geräteart {#have}

Die Geräteart wird unter **Extras › Einstellungen › Geräte** mit **Hinzufügen** gewählt.

| Hardware oder Gegenstelle | Geräteart |
|---|---|
| Transceiver mit USB-Soundkarte oder Soundkarten-Interface | `Soundmodem`, siehe [Soundmodem](page:soundmodem) |
| TNC2, TNC3, NinoTNC, Mobilinkd und andere TNCs mit KISS | `KISS`, siehe [KISS-TNC](page:kiss) |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710 | `KISS`, siehe [Kenwood](page:kiss#kenwood) |
| Digipeater über Internet oder HAMNET | `AXUDP`, siehe [AXUDP](page:axudp) |
| Benutzer von beliebigen Adressen, am eigenen Digipeater | `AXUDP-Userzugang`, siehe [AXUDP-Userzugang](page:axudp-users) |
| TNC2, TNC3 oder PTC-II mit WA8DED-Hostmode | `Hostmode`, siehe [Hostmode-TNC](page:hostmode) |
| TNC mit 6PACK, einzeln oder im Ring | `6PACK`, siehe [6PACK](page:sixpack) |
| USB-Modem AS296 oder AS607 von AATiS | `AATiS`, siehe [AATiS-Modems](page:aatis) |
| PR430, Quansheng UV-K5 V3 mit Paxon-Modem | `PR430`, siehe [PR430 und UV-K5 V3](page:pr430) |
| TNC7multi in der Stellung für FlexNet | `TNC7multi`, siehe [TNC7multi](page:tnc7multi) |
| Dire Wolf und andere Programme mit KISS über TCP | `Direwolf`, siehe [Direwolf](page:direwolf) |
| Programme mit AGWPE-Schnittstelle | `AGWPE`, siehe [AGWPE](page:agwpe) |
| FlexNet32 unter Windows | `PC/FlexNet`, siehe [PC/FlexNet](page:flexnet) |
| Gegenstelle, die nur AXIP unterstützt | `AXIP`, siehe [AXIP](page:axip) |
| TNC-Ring mit TRKISS | `SRP`, siehe [SRP-Ring](page:srp) |
| TNC4e am Netzwerk | `IPKISS`, siehe [IPKISS](page:ipkiss) |

Beherrscht ein TNC sowohl KISS als auch Hostmode, ist KISS vorzuziehen: Nur dann stehen alle AX.25-Parameter, AX.25 2.2 und die
vollständige Anzeige in Monitor und Link-Inspektor zur Verfügung.

## Mehrere Geräte {#several}

Bis zu 32 Geräte laufen gleichzeitig. Der Funkkanal wird beim Verbindungsaufbau gewählt. Was sich mehrere Geräte teilen können,
steht unter [Geräte verwalten](page:devices#several).
