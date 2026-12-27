::: since 4.0.4062
In de stand voor FlexNet spreekt de TNC7multi van IfD Güttner een eigen protocol. Paxon handelt daarbij laag 2 en de kanaaltoegang af en stelt
het modem van de TNC in, zonder het stuurprogramma `TncLink.dll` en op elk systeem.
:::

## Geschikte apparaten {#hardware}

| Apparaat | Opmerking |
|---|---|
| TNC7multi | 1200 baud AFSK en 9600 baud FSK, met een extra modem tot 115200 baud; USB en RS232 |

Deze soort apparaat is gemaakt naar het stuurprogramma van de fabrikant en nog niet met de TNC beproefd; reacties zijn welkom. In de standen
`1k2`, `9k6` en `3` tot en met `7` werkt de TNC7multi met [KISS](page:kiss) en de checksum SMACK, in stand `2` in
[hostmode](page:hostmode).

## Vereisten {#needs}

- schakelaar van de TNC in stand `1`,
- USB-kabel of seriële poort,
- boven 9600 baud een extra modem en TOS 1.16 of nieuwer.

## Instellen {#setup}

![De eigenschappen van een TNC7multi](scene:tnc7multi)

1. Zet de schakelaar van de TNC op `1`.
2. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `TNC7multi`.
3. Kies [**Poort**](page:devices#serial-ports) en **Baudrate**, zie hieronder.
4. Kies de **Radiosnelheid (bit/s)** en vul de **Modulatie (mVtt)** in die je transceiver nodig heeft.
5. Klik op **OK** en dan op **Toepassen**.

| Aansluiting | Baudrate af fabriek |
|---|---|
| USB, TOS 1.22 | 460800 |
| USB, oudere TOS | 115200 |
| RS232 | 38400 |

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **Baudrate** | tussen computer en TNC; minstens het viervoud van de radiosnelheid |
| **Radiosnelheid (bit/s)** | 1200 is AFSK, 9600 FSK; hogere snelheden vereisen het extra modem |
| **Modulatie (mVtt)** | uitgangsspanning van het modem, 100 tot 2200 mV; ze bepaalt de zwaai |
| **TxFIR (0-15)** | nummer van het zendfilter; standaard 0 |
| **TXDELAY** | tijd na het inschakelen van de zender in eenheden van 10 ms, hoogstens 51 |
| **RxMuteD (ms)** | dempt de ontvanger na het zenden; een hogere waarde helpt als de transceiver na het omschakelen storingen geeft |
| **Volledig duplex** | zendt zonder op een vrij kanaal te wachten |

Paxon stuurt de instellingen bij het openen van de poort, en opnieuw zodra de TNC ze na het inschakelen niet meer heeft. De led CON brandt
bij ontvangst, STA bij het zenden.

## Problemen oplossen {#trouble}

«TNC antwoordt niet»
:   De schakelaar staat niet op `1`, of de **Baudrate** is niet die van de aansluiting.

«Fout» met de naam van de poort
:   De poort ontbreekt, is door een ander programma bezet, of onder Linux ontbreekt het [recht](page:devices#serial-ports).

De transceiver zendt niet, hoewel de led PTT brandt
:   Controleer de PTT-lijn en verlaag de modulatie; bij een te hoge spanning zenden sommige transceivers niet.
