Ein *Gerät* ist für Paxon der Weg hinaus: eine Soundkarte, ein TNC oder eine Verbindung übers Netz. Hier findest du
heraus, welches du brauchst. Ausprobieren schadet nicht, du kannst jedes Gerät wieder entfernen.

## Die zwei einfachsten Wege {#easy}

*Du hast ein Funkgerät und einen Digipeater in Reichweite.*
:   Nimm die [Soundkarte als Modem](page:soundmodem). Mit einem Funkgerät, das eine eigene USB-Soundkarte hat, genügt
    ein USB-Kabel; sonst brauchst du ein kleines Interface.

*Du hast kein Funkgerät am Rechner, oder keinen Digipeater in Reichweite.*
:   Nimm [AXUDP](page:axudp), die Verbindung übers Internet oder HAMNET. Dafür brauchst du einen Digipeater, dessen
    Betreiber dich bei sich einträgt. Schreib ihm und nenne dein Rufzeichen.

## Ich habe … {#have}

Den Namen aus der rechten Spalte wählst du unter **Extras › Einstellungen › Geräte** nach einem Klick auf
**Hinzufügen**.

| Was du hast | Gerät in Paxon |
|---|---|
| Funkgerät mit Soundkarte oder Interface | `Soundmodem`, siehe [Soundkarte als Modem](page:soundmodem) |
| TNC2, TNC3, NinoTNC, Mobilinkd und ähnliche | `KISS`, siehe [KISS-TNC](page:kiss) |
| Kenwood TH-D72, TH-D74, TH-D75 oder TM-D710 | `KISS`, siehe [Kenwood](page:kiss#kenwood) |
| Digipeater, der dich über das Internet oder HAMNET annimmt | `AXUDP`, siehe [AXUDP](page:axudp) |
| Dire Wolf oder ein anderes Programm mit KISS über TCP | `Direwolf`, siehe [Direwolf](page:direwolf) |
| ein Programm mit AGWPE-Schnittstelle | `AGWPE`, siehe [AGWPE](page:agwpe) |
| TNC mit 6PACK | `6PACK`, siehe [6PACK](page:sixpack) |
| TNC mit Hostmode, zum Beispiel PTC-II oder TNC2 mit »The Firmware« | `Hostmode`, siehe [Hostmode-TNC](page:hostmode) |
| Funkgerät PR430 oder Quansheng UV-K5 V3 mit Paxon-Modem | `PR430`, siehe [PR430 und UV-K5 V3](page:pr430) |
| USB-Modem AS296 oder AS607 von AATiS | `AATiS`, siehe [AATiS-Modems](page:aatis) |
| FlexNet32 unter Windows | `PC/FlexNet`, siehe [PC/FlexNet](page:flexnet) |
| Gegenstation, die nur AXIP kann | `AXIP`, siehe [AXIP](page:axip) |
| mehrere TNCs mit TRKISS in einem Ring | `SRP`, siehe [SRP-Ring](page:srp) |
| TNC4e am Netzwerk | `IPKISS`, siehe [IPKISS](page:ipkiss) |

Jede dieser Seiten nennt weitere geeignete Geräte.

Hast du die Wahl zwischen KISS und Hostmode, nimm KISS: Dann rechnet Paxon selbst, und du siehst im Monitor alles.

## Mehrere Geräte {#several}

Du kannst mehrere Geräte zugleich benutzen, etwa ein Funkgerät und zwei Verbindungen übers Internet. Paxon hört dann auf
allen, und beim Verbinden wählst du unter **Kanäle**, worüber du rufst. Mehr dazu steht unter
[Geräte verwalten](page:devices).

## Weiter {#next}

Richte dein Gerät nach seiner Seite ein. Wird der Punkt am Antennensymbol rechts in der Menüzeile grün, ist alles bereit
für [die erste Verbindung](page:first-connection).
