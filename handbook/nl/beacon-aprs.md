Bakens worden als UI-frames verzonden, eenmalig of periodiek, als tekst of als APRS-positie.

## Tekstbaken {#text}

1. Kies **Verbinding › Baken** en in de lijst van bakens **Nieuw**.
2. Kies onder **Kanaal** het radiokanaal en daaronder de roepnaam.
3. Laat de soort op **Tekst** staan en vul de tekst in.
4. **Verzenden** zendt het baken één keer uit.

**Doel en digipeaters** bevat het doel, standaard `BEACON`, en daarachter zo nodig het digipeaterpad zoals bij het
[verbinden](page:connecting#path).

## APRS-positie {#aprs}

APRS draait in Europa overwegend op 144,800 MHz met 1200 bit/s AFSK.

![Een baken als APRS-positie](scene:beacon)

1. Kies **Verbinding › Baken**, **Nieuw** en dan **APRS-positie**.
2. Vul onder **Positie** de locator in, bijvoorbeeld `JO40IC`, of coördinaten als `50.1100 8.6800`. Met de locator wordt alleen het
   midden van het vak uitgezonden, voor als de precieze standplaats niet openbaar moet worden.
3. Kies **Symbool** en **Opmerking**.
4. Controleer het voorbeeld van het frame en klik op **Verzenden**.

Standaard is het pad `APRS WIDE2-1`, dus één herhaling door een digipeater. Voor mobiele en portabele stations met klein vermogen is
`APRS WIDE1-1 WIDE2-1` gebruikelijk. Langere paden belasten het kanaal onnodig.

Gebruik voor APRS een andere SSID dan voor verbindingen.

## Periodiek uitzenden {#repeat}

**Herhalen om de** bepaalt het interval, 1 tot 1440 minuten. Voor vaste stations is 30 minuten passend, voor tekstbakens eerder meer.

Een symbool rechts in de menubalk geeft aan dat er bakens actief zijn. De lijst onder **Verbinding › Baken** bevat alle periodieke
bakens met laatste en volgende uitzending. Het vakje schakelt een baken in en uit; met **Nieuw**, **Wijzigen** en **Verwijderen** beheer
je de vermeldingen.

Bakens stoppen met het programma; draait Paxon zonder venster [op de achtergrond](page:connecting#quit) door, dan worden ook zij verder
uitgezonden. **Ook na een herstart verzenden** zet ze bij de volgende start voort. In beide gevallen werkt de zender onbemand.

Wacht een baken bij soundmodem, AATiS-modem, 6PACK, TNC7multi of PR430 langer dan een minuut op een vrij kanaal, dan vervalt die uitzending.

## Variabelen {#variables}

Tekst en opmerking worden bij elke uitzending opnieuw ingevuld:

| Variabele | Waarde |
|---|---|
| `%T`, `%D` | tijd, datum |
| `%C` | eigen roepnaam |
| `%V`, `%U` | versie en looptijd van Paxon |
| `%(weather.txt)` | eerste regel van het bestand `weather.txt` in de map `Beacons` naast het instellingenbestand |
| `%%` | procentteken |

::: since 4.0.4069
| Variabele | Waarde |
|---|---|
| `%M` | roepnamen waarvoor post in de ingebouwde mailbox ligt, anders `none` |
:::

Ontbreekt het bestand of is de eerste regel leeg, dan vervalt de uitzending; de lijst toont de reden.

## APRS ontvangen {#others}

De [monitor](page:monitor) decodeert APRS-frames:

- posities met locator, koers en hoogte, ook met de extra decimalen uit `!DAO!`,
- vermogen, antenne en bereik (`PHG`, `RNG`),
- status en transceiver van Mic-E-stations, ruwe NMEA-regels van gps-ontvangers,
- objecten, berichten, weer en telemetrie, die laatste met de waarden zoals verzonden.

Een kaartweergave is er niet; daarvoor kun je een [APRS-programma via Paxon](page:other-programs) gebruiken.

::: more
UI-frames met de hand verzend je via de monitor: met de monitor gekozen stelt **Verbinden** doel en pad in.
:::
