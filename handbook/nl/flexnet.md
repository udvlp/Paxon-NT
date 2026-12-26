Paxon gebruikt de radiokanalen van een PC/FlexNet-installatie (FlexNet32 van DK7WJ) onder Windows. Laag 2 draait in FlexNet; andere
FlexNet-toepassingen kunnen ernaast werken.

FlexNet speciaal voor Paxon installeren loont meestal niet, omdat Paxon de meeste modems en TNC’s
[rechtstreeks](page:choose-device#have) aanstuurt.

## Geschikte apparaten {#hardware}

Alle apparaten met een stuurprogramma voor FlexNet32. Zinvol is dat voor modems die Paxon niet rechtstreeks ondersteunt:

| Apparaat | FlexNet-stuurprogramma |
|---|---|
| BayCom-modem op de seriële poort, 1200 baud | `SER12` |
| BayCom-modem op de parallelle poort, 9600 baud | `PAR96` |
| USCC-kaart en EPP-adapter van BayCom | `USCC`, `EPP` |
| YAM-modem | `YAM` |

Deze stuurprogramma’s benaderen de hardware rechtstreeks en werken meestal niet met USB-adapters. Of ze onder een actuele Windows nog
werken, moet je per geval nagaan.

## Vereisten {#needs}

- Windows; onder Linux en macOS is dit soort apparaat niet beschikbaar,
- FlexNet32 met minstens één ingesteld kanaal. Het maakt geen deel uit van Paxon.

## Instellen {#setup}

1. Controleer in FlexNet of de kanalen werken.
2. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `PC/FlexNet`.
3. Klik op **OK** en dan op **Toepassen**.
4. Bevestig de vraag van Gebruikersaccountbeheer voor `paxon-flexnet.exe`.

De FlexNet-kernel kan alleen met beheerdersrechten worden geladen. Alleen het hulpprogramma krijgt die, niet Paxon.

## Controleren {#check}

De **Eigenschappen** tonen de FlexNet-versie en onder **Kanalen** de radiokanalen, die ook het dialoogvenster **Verbinden** aanbiedt.

Heeft FlexNet eigen links naar digipeaters, dan verzorgt het de routering naar verre doelen. Kies daarvoor het kanaal zonder nummer.

## Instellingen {#settings}

Op de [naam](page:devices#name) na stel je alle parameters in FlexNet in. De pagina **AX.25** vervalt, de
[linkinspector](page:ax25#inspector) toont maar een deel van de waarden.

## Problemen oplossen {#trouble}

«DLL niet gevonden»
:   `flxapi32.dll` ontbreekt in de FlexNet-map. Installeer FlexNet opnieuw, of zet de omgevingsvariabele `flexnet` op de map ervan en
    start Paxon opnieuw.

«FlexNet heeft beheerdersrechten nodig; het verzoek is geweigerd»
:   Schakel het apparaat onder **Apparaten** uit, klik op **Toepassen**, schakel het weer in en klik nogmaals op **Toepassen**.

«FlexNet-hulpprogramma niet gevonden»
:   `paxon-flexnet.exe` ontbreekt in de programmamap. Installeer Paxon opnieuw.

«FlexNet is alleen onder Windows beschikbaar»
:   Gebruik een van de [andere soorten apparaten](page:choose-device#have).

De lijst **Kanalen** is leeg
:   In FlexNet is geen kanaal ingesteld.
