De soundmodem moduleert en demoduleert in software via een geluidskaart. HDLC, kanaaltoegang en laag 2 draaien in Paxon; een TNC of een
extra programma is niet nodig.

| Modus | Modulatie | Gebruik |
|---|---|---|
| 300 bit/s | AFSK, 1600/1800 Hz | HF |
| 1200 bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 bit/s | FSK volgens G3RUH | 70 cm |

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

## Zendniveau en zwaai {#transmit-level}

Het zendniveau bepaalt bij FM de zwaai. Richtwaarden zijn 3 tot 3,5 kHz bij AFSK met 1200 bit/s in het 25 kHz-raster en ongeveer 3 kHz
bij 9600 bit/s; in het 12,5 kHz-raster navenant minder. Te veel zwaai leidt tot begrenzing in de modulator en vervorming bij het
tegenstation.

Kun je niet meten, begin dan met **Zendniveau** 50 en verlaag het niveau tot het tegenstation nog net foutloos bevestigt, en ga er dan
iets boven zitten. Bij SSB op HF mag de ALC niet aanspreken.

Compressor, ruisonderdrukking en klankverbeteringen in de transceiver en in het besturingssysteem moeten uitgeschakeld zijn.

## Testsignalen {#test-signals}

**Kalibreren** in de lijst met apparaten zendt het gekozen signaal een minuut lang of tot **Stoppen** uit:

- 300 en 1200 bit/s: `Mark`, `Space` of de afwisseling van beide,
- 9600 bit/s: wisseltoon of bitfouttest. De bitfouten telt een tegenstation met Paxon NT op de pagina **Ontvangst**.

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
