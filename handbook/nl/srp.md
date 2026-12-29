SRP (Serial Ring Protocol van DL1GJI, in (X)NET SRPM genoemd) laat meerdere TNC’s met samen tot 16 radiopoorten in een ring op één
seriële poort werken. De kanaaltoegang zit in de TNC’s, laag 2 in Paxon. Voor één TNC is [6PACK](page:sixpack) of
[KISS](page:kiss) de eenvoudigere keuze.

## Geschikte apparaten {#hardware}

| Apparaat | Opmerking |
|---|---|
| TNC2, bijvoorbeeld TNC2C en TNC2H | met TRKISS in de EPROM; zonder ombouw hooguit 19200 baud |
| TNC3, bijvoorbeeld TNC3S | met TRKISS; per modem één radiopoort |
| SCS PTC-IIpro en DR-7800 | omschakelen met een sjabloon, zie hieronder |

## Vereisten {#needs}

- dezelfde baudrate bij alle TNC’s,
- bekabeling als ring: TXD van de computer naar RXD van de eerste TNC, de TXD daarvan naar de volgende, de laatste terug naar de
  computer,
- seriële poort of USB-adapter.

## Instellen {#setup}

1. Bekabel de TNC’s volgens hun handboek als ring.
2. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `SRP`.
3. Kies **Poort** en **Baudrate**; standaard is 19200 baud.
4. Vul de **Ringpoort** in. De radiopoorten zijn in de volgorde van de ring genummerd, vanaf 0.
5. Voeg voor elke volgende radiopoort, ook voor de tweede van een TNC3, een apparaat op dezelfde poort toe en klik op
   **Toepassen**. Baudrate en RTS/CTS-handshake zijn gelijk voor alle apparaten op één poort.

TNC’s van SCS moeten eerst worden omgeschakeld: kies op de pagina **KISS-modus** het **Sjabloon** en klik op **Invullen**, alleen bij één
van de apparaten van de ring. Paxon verzendt de regels zolang de ring niet antwoordt; het laatst gesloten apparaat verlaat de modus weer.
Bij TNC’s met TRKISS is dat niet nodig.

Zodra de TNC’s ze melden, noemt de status versie en modembaudrate.

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **Ringpoort** | radiopoort in de ring, vanaf 0 |
| **TXDELAY**, **Persistentie**, **Slottime**, **TXTAIL** | worden per radiopoort naar de TNC gestuurd |

## Problemen oplossen {#trouble}

«Geen poort … in de ring»
:   Het getal tussen haakjes noemt de aanwezige radiopoorten. Het tellen begint bij 0.

«TNC antwoordt niet»
:   De ring is onderbroken: controleer voeding en bekabeling van alle TNC’s en hun baudraten.

«… bezet door een ander apparaat met andere instellingen»
:   Apparaten op dezelfde poort hebben verschillende baudraten of een verschillende RTS/CTS-handshake.
