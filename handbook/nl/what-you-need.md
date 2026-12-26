Packet radio brengt gegevens over met het protocol AX.25. Bij een verbinding bewaakt laag 2 het traject: het tegenstation
bevestigt elk I-frame, ontbrekende frames worden herhaald. Zonder verbinding worden UI-frames verzonden, bijvoorbeeld bij bakens
en APRS; die worden niet bevestigd.

![Van de computer via de transceiver naar de digipeater en de mailbox](drawing:station)

## Roepnaam {#licence}

Elk frame draagt de roepnaam van de afzender. Ook via [AXUDP](page:axudp) is een geldige roepnaam nodig, want het tegenstation
kan de verbinding doorgeven naar een radiokanaal.

Alleen ontvangen kan zonder ingevulde roepnaam; de [monitor](page:monitor) toont alle frames op het kanaal.

## Computer {#computer}

Paxon draait op Linux, op macOS vanaf versie 11 en op Windows vanaf Windows 7 SP1, ook op een Raspberry Pi. Bijzondere
rekenkracht is niet nodig, ook niet voor de soundmodem. Op Linux heeft het venster X11 of Wayland nodig.

## Toegang tot het radiokanaal {#device}

*Geluidskaart*
:   Paxon moduleert en demoduleert zelf: AFSK met 300 en 1200 bit/s, FSK volgens G3RUH met 9600 bit/s. Nodig is een LF-verbinding
    met PTT, via een interface of de USB-geluidskaart in de transceiver.

*TNC*
:   Modem en HDLC zitten in de TNC. Ondersteund worden onder andere KISS, 6PACK en hostmode.

*IP*
:   AXUDP brengt AX.25-frames via internet of HAMNET naar een digipeater, zonder eigen transceiver.

Welk soort apparaat bij welke hardware hoort, staat onder [Apparaat kiezen](page:choose-device).

## Tegenstation {#other-station}

Voor de eerste verbinding heb je een digipeater of mailbox binnen bereik nodig, met frequentie, offset en datasnelheid. Op 2 m is
1200 bit/s AFSK gebruikelijk, op 70 cm ook 9600 bit/s FSK.
