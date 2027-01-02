6PACK brengt naast de frames ook DCD en zendstatus van de TNC in real time over. De kanaaltoegang regelt daarom Paxon, en tot zeven TNC’s
kunnen in een ring op één seriële poort werken. Paxon gedraagt zich daarbij als het FlexNet-stuurprogramma `6pack.dll`.

## Geschikte apparaten {#hardware}

| Apparaat | Opmerking |
|---|---|
| TNC2, bijvoorbeeld TNC2C en TNC2H | met de EPROM `6pack.bin` van de FlexNet-groep |
| TNC3S | met 6PACK-firmware; de twee modems zijn twee apparaten in Paxon. In deze vorm beproefd. |
| Quansheng UV-K5 V3 | met 6PACK-firmware; met [`PR430`](page:pr430#uv-k5) stuurt Paxon bovendien de frequentie |

Voor de PR430 is er een [eigen soort apparaat](page:pr430).

## Vereisten {#needs}

- een of meer TNC’s met 6PACK-firmware,
- seriële poort of USB-adapter,
- dezelfde baudrate bij alle TNC’s.

Een enkele TNC sluit je op de gebruikelijke manier aan. In een *ring* gaat TXD van de computer naar RXD van de eerste TNC, de TXD daarvan
naar de volgende en de laatste terug naar de computer; bijzonderheden staan in het handboek van de TNC’s.

## Instellen {#setup}

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `6PACK`.
2. Kies **Poort** en **Baudrate**.
3. Vul het **TNC-nummer** in: 0 voor de eerste of enige TNC.
4. Klik op **OK**.
5. Voeg voor elke volgende TNC een apparaat toe met dezelfde poort en baudrate en het volgende nummer.
6. Klik op **Toepassen**.

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **TNC-nummer** | plaats in de ring, 0 tot 6 |
| **TXDELAY** | tijd na het opkomen van de zender in eenheden van 10 ms; 15 is 150 ms |
| **Persistentie**, **Slottime** | kanaaltoegang volgens p-persistentie, gebruikelijk 63 en 10 (100 ms) |
| **Volledig duplex** | zendt zonder op de DCD te letten; alleen bij gescheiden zend- en ontvangstfrequentie |

## Kalibreren {#calibrate}

**Kalibreren** onder **Extra › Instellingen › Apparaten** laat de TNC een testsignaal uitzenden om de zwaai in te stellen: vier
uitzendingen van elk ongeveer 15 seconden binnen een minuut, voortijdig te beëindigen met **Stoppen**.

::: tip
Gebruik daarbij een kunstantenne of een vrije frequentie.
:::

## Controleren {#check}

Anders dan bij KISS melden de TNC’s zich bij de initialisatie. De status **Gereed** bevestigt dus ook dat de TNC antwoordt.

## Problemen oplossen {#trouble}

«TNC antwoordt niet»
:   Controleer voeding, bekabeling, baudrate en firmware. In een ring onderbreekt één uitgevallen TNC de communicatie met alle TNC’s.

«… bezet door een ander apparaat met andere instellingen»
:   Apparaten op dezelfde poort hebben verschillende baudraten of een verschillende RTS/CTS-handshake.

Ontvangst werkt, de zender komt niet op
:   De TNC meldt voortdurend DCD. Bij modems met eenvoudige draaggolfdetectie moet de squelch dicht zijn.
