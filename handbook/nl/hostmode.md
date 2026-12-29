In WA8DED-hostmode draait laag 2 in de TNC: die maakt verbindingen, bevestigt en herhaalt. Paxon wisselt met hem alleen commando’s en
gebruikersgegevens uit.

## Hostmode, 6PACK of KISS {#or-kiss}

| | Hostmode | [6PACK](page:sixpack), [KISS](page:kiss) |
|---|---|---|
| Laag 2 | in de TNC | in Paxon |
| gelijktijdige verbindingen | begrensd door de kanalen van de TNC | begrensd door de kanalen in Paxon |
| AX.25-parameters, AX.25 2.2 | afhankelijk van de firmware, via de commando’s daarvan | pagina [**AX.25**](page:ax25) van het apparaat |
| [Linkinspector](page:ax25#inspector) | beperkt | volledig |

Kies liever 6PACK, anders KISS. «The Firmware» kent hostmode en KISS; voor 6PACK is [aparte firmware](page:sixpack#hardware) nodig.

## Geschikte apparaten {#hardware}

| Apparaat | Opmerking |
|---|---|
| TNC2, bijvoorbeeld TNC2C en TNC2H | met «The Firmware» of WA8DED-firmware in de EPROM |
| TNC3, bijvoorbeeld TNC3S | hostmode in de originele firmware |
| DR-9400, DR-7x00, PTC-II (SCS) | eigen apparaattype `SCS PACTOR/PR`, zie [PACTOR met SCS-modems](page:pactor) |
| SCS Tracker en DSP TNC | via USB als seriële poort |

De gegevens berusten op de documentatie van de fabrikanten; niet elk apparaat is met Paxon NT beproefd.

Niet geschikt zijn TNC’s met een eigen host mode van de fabrikant, zoals Kantronics KPC-3 en KAM of AEA PK-232. Gebruik die met
[KISS](page:kiss).

## Vereisten {#needs}

- TNC met WA8DED-hostmode; TAPR-firmware in de TNC2 ondersteunt die niet,
- seriële poort of USB-adapter,
- de terminalbaudrate van de TNC, gebruikelijk zijn 9600 of 38400.

## Instellen {#setup}

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `Hostmode`.
2. Kies [**Aansluiting**](page:devices#serial-ports) en **Baudrate**; standaard is 38400 baud.
3. Klik op **OK** en dan op **Toepassen**.

Paxon schakelt de TNC naar hostmode en zet op de kanalen ervan de eigen roepnamen. De status gaat van «Overschakelen naar hostmode»
naar **Gereed**.

## Initialisatie {#init}

**Initialisatie** bevat commando’s die bij het openen worden verzonden, **Deïnitialisatie** die bij het sluiten; één commando per regel,
zonder `Esc` ervoor. Voorbeelden voor «The Firmware»:

| Regel | Betekenis |
|---|---|
| `T 25` | TXDELAY 250 ms |
| `P 63` | persistentie |
| `W 10` | slottime 100 ms |
| `O 4` | maxframe 4 |

Commando’s met de beginletters `C`, `D`, `I`, `M`, `Q` en `Y` slaat Paxon over, omdat het verbindingen, roepnamen, monitor en aantal
kanalen zelf beheert. De antwoorden van de TNC staan in de monitor.

## Controleren {#check}

De [monitor](page:monitor) toont alleen wat de TNC in hostmode meldt. Frames met een andere laag 3 dan tekst ontbreken, afhankelijk van
de firmware.

## Problemen oplossen {#trouble}

«TNC antwoordt niet»
:   Controleer voeding, kabel en baudrate; bij de TNC2 stel je die met DIP-schakelaars in.

«Overschakelen naar hostmode» blijft staan
:   De firmware kent geen hostmode, of de TNC staat nog in KISS-modus. Schakel hem uit en weer in, of gebruik hem als
    [KISS](page:kiss)-apparaat.

Inkomende verbindingen worden geweigerd hoewel er in Paxon kanalen vrij zijn
:   De kanalen van de TNC zijn bezet; oudere firmware heeft er vaak maar vier.
