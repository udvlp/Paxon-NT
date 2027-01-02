De soundmodem moduleert en demoduleert in software via een geluidskaart. HDLC, kanaaltoegang en laag 2 draaien in Paxon; een TNC of een
extra programma is niet nodig.

| Modus | Modulatie | Gebruik |
|---|---|---|
| 1200 bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 bit/s | FSK volgens G3RUH | 70 cm |

::: since 4.0.4070
Op HF komt daar [Robust Packet](page:soundmodem#robust-packet) met 200 of 600 bit/s bij. Het vervangt AFSK met 300 bit/s: een zo ingestelde
soundmodem werkt met R300 verder.
:::

## Vereisten {#needs}

- *Transceiver met USB-geluidskaart*: USB-kabel.
- *Andere transceivers*: interface met USB-geluidskaart en PTT-schakeling, bijvoorbeeld Digirig of SignaLink USB, met passende kabel.

Bij 1200 bit/s zijn de luidspreker- en microfoonaansluiting genoeg. 9600 bit/s vereist een data-aansluiting met rechtstreekse toegang
tot discriminator en modulator, zonder de-emphasis en pre-emphasis, en een geluidskaart met een samplefrequentie van minstens 38400 Hz.

![LF in beide richtingen en PTT-lijn](drawing:sound-card)

## Geschikte apparaten {#hardware}

| Apparaat | **PTT** |
|---|---|
| Icom IC-705, IC-7300, IC-9700 | `CI-V` via de USB-kabel |
| Yaesu FT-991A, Kenwood TS-590SG en andere met USB-geluidskaart | `RTS` of `DTR`, afhankelijk van de menu-instelling van de transceiver |
| SignaLink USB | **geen** (VOX in de interface) |
| Digirig Mobile | `RTS` |
| AIOC voor portofoons van Baofeng, Quansheng en dergelijke | `CM108` |
| DRA-serie en RA-35 van Masters Communications | `CM108` |

De gegevens berusten op de documentatie van de fabrikanten; niet elk apparaat is met Paxon NT beproefd.

## Instellen {#setup}

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `Soundmodem`.
2. Kies bij **Ingang (opname)** en **Uitgang (weergave)** de geluidskaart van de interface, niet het standaardapparaat van het systeem;
   anders worden ook systeemgeluiden uitgezonden.
3. Kies de **Modus**.
4. Kies onder **PTT** hoe de zender wordt geschakeld.
5. Klik op **OK** en dan op **Toepassen**.

![De eigenschappen van de soundmodem](scene:soundmodem)

## PTT {#ptt}

| **PTT** | Schakeling van de zender |
|---|---|
| **geen** | VOX in interface of transceiver |
| `RTS`, `DTR` | stuurlijn van een seriële poort, gekozen bij **PTT-poort** |
| `CM108` | GPIO-pin van een USB-geluidschip uit de CM108-familie; gebruikelijk is **GPIO** 3 |
| `CI-V` | CAT-commando aan Icom-transceivers; adres en baudrate zoals in de transceiver ingesteld |

CI-V is beproefd met de IC-9700.

## Ontvangstniveau {#receive-level}

De pagina **Ontvangst** van de eigenschappen toont niveau en statistiek van de lopende demodulator:

![Het ontvangstniveau is goed ingesteld](scene:soundmodem-reception)

**Opnameniveau** beoordeelt het niveau («te zacht», «goed», «overstuurd»); daaronder staat of het kanaal vrij of bezet is en hoeveel
frames zijn ontvangen, door FEC gecorrigeerd en beschadigd. De lijst met apparaten toont dit in het kort.

1. Open de squelch volledig. Paxon leidt de DCD af uit de demodulator, niet uit de squelch.
2. Stel het opnameniveau zo in dat **Laatste frame** -20 tot -6 dB toont en **Opnameniveau** «goed».

Loopt **Frames beschadigd** sterk op ten opzichte van **Frames ontvangen**, dan is de ingang overstuurd, het niveau te laag of het
signaal te zwak.

## Waterval {#waterfall}

::: since 4.0.4070
**Beeld › Waterval** toont het spectrum van de opname in de tijd, tien regels per seconde, de nieuwste bovenaan:

![Pakketten van drie stations, het middelste zit 90 Hz te hoog](scene:waterfall)

De stippellijnen markeren de plaats van het signaal: bij Robust Packet de twee buitenste draaggolven (1290 en 1710 Hz), bij AFSK de twee
tonen. Stem de transceiver zo af dat de pakketten van het tegenstation ertussen liggen. Bij 9600 bit/s zijn er geen lijnen.

De kleuren richten zich naar de ruis. Is het bovenste deel van het spectrum steeds donker, dan begrenst het filter van de transceiver.
:::

::: since 4.0.4071
Eigen uitzendingen, ook de testsignalen, verschijnen op een gelijkmatig donkere achtergrond als een sterk station, ongeacht het
zendniveau: Paxon toont wat het aan de geluidskaart geeft, niet het signaal van de zender. Bij **Volledig duplex** loopt in plaats daarvan
de opname door.
:::

## Robust Packet {#robust-packet}

::: since 4.0.4070
Robust Packet (RPR) van SCS verzendt AX.25 op HF in pakketten met eigen foutcorrectie: acht draaggolven van elk 50 Bd tussen 1290 en
1710 Hz, convolutiecode en interleaver over het hele pakket. Paxon decodeert zwakke pakketten iteratief (turbo) en volgt daarbij de fase van
elke draaggolf over alle symbolen. Bij ruis is zo een signaal-ruisverhouding van ongeveer −8,5 dB (in 3 kHz) genoeg voor R300 en −3 dB voor
R600. Laag 2 blijft AX.25.

| **Modus** | Netto | Bakens, APRS en andere UI-frames |
|---|---|---|
| `Robust Packet R300` | 200 bit/s | gaan met R300 |
| `Robust Packet R600` | 600 bit/s | gaan met R600 |

- Beide snelheden worden altijd ontvangen.
- Verbindingen beginnen met R300. Daarna beveelt elk station het andere in elk pakket de snelheid aan die zijn ontvangst toelaat; blijft een
  antwoord uit, dan gaat het met R300 verder. Bij ruis beveelt Paxon R600 aan vanaf een signaal-ruisverhouding van ongeveer −1 dB.
- Frames van een verbinding delen een pakket: tot acht, bij R300 hoogstens 300 bytes, bij R600 560.
- **Foutcorrectie** en **2200 Hz versterken** gelden hier niet.
- Beide stations gebruiken dezelfde zijband, gebruikelijk is USB. Het midden van het signaal ligt 1500 Hz boven de draaggolffrequentie op het
  display; de ontvanger compenseert een afwijking tot 180 Hz. Bij het afstemmen helpt de [waterval](page:soundmodem#waterfall).
- Het gemiddelde vermogen ligt 3,5 dB onder het piekvermogen (PEP): 100 W PEP is gemiddeld 45 W. Kies een niveau waarbij de ALC niet
  regelt.

Een pakket duurt bij R300 tot 13 seconden. Verlaag op de pagina [**AX.25**](page:ax25#page) **Maxframe (1-7)** naar 2 of 3.

De methode is op HF beproefd met WinRPR aan de andere kant, maar nog niet met modems van SCS.
:::

## Zendniveau en zwaai {#transmit-level}

Het zendniveau bepaalt bij FM de zwaai. Richtwaarden zijn 3 tot 3,5 kHz bij AFSK met 1200 bit/s in het 25 kHz-raster en ongeveer 3 kHz
bij 9600 bit/s; in het 12,5 kHz-raster navenant minder. Te veel zwaai leidt tot begrenzing in de modulator en vervorming bij het
tegenstation.

Kun je niet meten, begin dan met **Zendniveau** 50 en verlaag het niveau tot het tegenstation nog net foutloos bevestigt, en ga er dan
iets boven zitten. Bij SSB op HF mag de ALC niet aanspreken.

Compressor, ruisonderdrukking en klankverbeteringen in de transceiver en in het besturingssysteem moeten uitgeschakeld zijn.

::: since 4.0.4074
Een gewijzigd **Zendniveau** werkt vanaf **Toepassen**, ook op een lopend testsignaal en zonder bestaande verbindingen te verbreken.
:::

## Niveau van de twee tonen {#emphasis}

Bij 1200 bit/s via de microfoonaansluiting verzwakt het filter van sommige transceivers de toon van 2200 Hz sterker dan die van 1200 Hz.
Bij ontvangst compenseert Paxon dat zelf; oudere modems, zoals die met de TCM3105, decoderen zulke signalen slecht. **2200 Hz versterken**
gaat dit bij het zenden tegen, met -12 tot 12 dB; een negatieve waarde verzwakt 2200 Hz. De sterkste van de twee tonen houdt het
**Zendniveau**, de andere wordt zachter.

1. Zend met **Kalibreren** na elkaar `Mark` (1200 Hz) en `Space` (2200 Hz) uit en vergelijk de zwaai.
2. Stel **2200 Hz versterken** zo in dat die bij beide ongeveer gelijk is.
3. Stel daarna het **Zendniveau** opnieuw in.

## Testsignalen {#test-signals}

**Kalibreren** in de lijst met apparaten zendt het gekozen signaal een minuut lang of tot **Stoppen** uit:

- 1200 bit/s: `Mark`, `Space` of de afwisseling van beide,
- 9600 bit/s: wisseltoon of bitfouttest. De bitfouten telt een tegenstation met Paxon NT op de pagina **Ontvangst**.

::: since 4.0.4070
Bij Robust Packet zendt de wisseltoon alle acht draaggolven met dezelfde uitsturing als bij pakketten uit, om de ALC in te stellen.
:::

## Overige parameters {#settings}

| Instelling | Betekenis |
|---|---|
| **Foutcorrectie** | FEC van de verzonden frames. **geen**: gewoon AX.25. `FX.25`: Reed-Solomon-controlebytes die oudere ontvangers negeren. `IL2P`: alleen door IL2P-stations te decoderen, met of zonder CRC. Ontvangen worden altijd alle drie. |
| **Kanaal** | linker- of rechterkanaal van de geluidskaart |
| **TXDELAY** | tijd tussen het opkomen van de zender en het eerste frame in eenheden van 10 ms; 30 is 300 ms |
| **Persistentie**, **Slottime** | kanaaltoegang volgens p-persistentie; slottime in eenheden van 10 ms |

## Meerdere soundmodems op één geluidskaart {#shared}

*Twee transceivers*
:   Eén op het linker, één op het rechter **Kanaal**, elk met eigen PTT, bijvoorbeeld `RTS` en `DTR` van dezelfde seriële poort.

*1200 en 9600 bit/s op één transceiver*
:   Kies bij beide dezelfde geluidsapparaten, kanalen en dezelfde PTT. Ze wachten dan op elkaar; terwijl de ene zendt, zendt en ontvangt
    de andere niet.

## Problemen oplossen {#trouble}

«Geluidsapparaat … niet gevonden»
:   De interface ontbreekt of heeft na het omsteken een andere naam. Kies hem opnieuw.

Geen ontvangstniveau
:   Verkeerde ingang, of het besturingssysteem weigert de toegang tot de microfoon. De toestemming staat onder macOS en
    Windows in «Privacy en beveiliging».

De zender komt niet op
:   Controleer het soort **PTT** en de poort. Onder Linux vereist `CM108` schrijfrecht op `/dev/hidraw*`, een seriële poort de groep
    [`dialout`](page:devices#serial-ports).

De zender komt op, het tegenstation antwoordt niet
:   Meestal is de zwaai te groot of de TXDELAY te kort. Verlaag het **Zendniveau** en verhoog de **TXDELAY**.
