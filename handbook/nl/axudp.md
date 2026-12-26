AXUDP brengt AX.25-frames in UDP-datagrammen over via internet of HAMNET. Elk apparaat vormt één traject naar een tegenstation, meestal
een digipeater.

## Geschikte tegenstations {#hardware}

| Software van het tegenstation | Opmerking |
|---|---|
| (X)NET | beproefd met 1.39 |
| LinBPQ en BPQ32 | beproefd; invoer bij de beheerder met `MAP` |
| FlexNet32 | beproefd, met het AXUDP-stuurprogramma |
| `ax25ipd` onder Linux | |
| Paxon NT en Paxon 3 | rechtstreeks traject tussen twee terminals |

## Vereisten {#needs}

De beheerder van het tegenstation moet het traject aan zijn kant invoeren. Uit te wisselen zijn:

| Gegeven van het tegenstation | Jouw gegeven |
|---|---|
| adres, bijvoorbeeld `axudp.example.org` | roepnaam met SSID |
| UDP-poort, gebruikelijk 10093 | UDP-poort, indien gevraagd |
| | vast adres of dynamische DNS-naam, indien gevraagd |

Veel digipeaters leren het afzenderadres zelf; dan is je eigen adres niet nodig.

## Instellen {#setup}

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `AXUDP`.
2. Vul onder **Tegenstation (adres of naam)** adres en poort in.
3. De lokale poort blijft 10093, tenzij iets anders is afgesproken.
4. Geef als naam de roepnaam van de digipeater op; die verschijnt in het dialoogvenster **Verbinden**.
5. Klik op **OK** en dan op **Toepassen**.

![De eigenschappen van een AXUDP-apparaat](scene:axudp)

## Router en firewall {#router}

Paxon zendt elke 25 seconden een leeg datagram, zodat de NAT-toewijzing in de router blijft bestaan. Voor uitgaande verbindingen is dat
meestal genoeg.

![Twee computers achter routers, en welk adres waar hoort](drawing:axudp)

Moet het tegenstation je altijd kunnen bereiken, dan is in de router port forwarding van UDP 10093 naar de computer nodig, en
toestemming in de firewall daarvan.

## Meerdere tegenstations {#several}

Elk tegenstation krijgt een eigen apparaat. Alle apparaten kunnen dezelfde lokale poort gebruiken; het afzenderadres bepaalt wat bij
welk apparaat hoort.

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **UDP-poort van tegenstation** | doelpoort |
| **Lokale UDP-poort** | ontvangstpoort, bij het tegenstation als doelpoort in te voeren; onder 1024 (bijvoorbeeld 93) is onder Linux een [recht](page:ipkiss#rights) nodig |
| **Keepalive-interval in seconden (0 = uit)** | tijd tussen de lege datagrammen die de NAT-toewijzing openhouden |

## Problemen oplossen {#trouble}

**Gereed**, maar geen antwoord
:   De status zegt alleen dat de socket is geopend. Toont de monitor uitsluitend verzonden frames, dan ontbreekt de invoer bij het
    tegenstation, of kloppen adres en poort daar niet.

«Adres … niet gevonden»
:   De naam is niet om te zetten in een adres: controleer schrijfwijze of netwerktoegang.

«Een ander apparaat heeft het tegenstation … al»
:   Twee apparaten hebben hetzelfde tegenstation en dezelfde lokale poort.

«Datagrammen verworpen wegens verkeerde checksum (FCS)»
:   Op de poort komen gegevens binnen die geen AXUDP zijn. Af en toe is dat onschuldig.

::: warning
AXUDP kent geen authenticatie. Paxon accepteert alleen datagrammen van het ingevulde adres, maar afzenderadressen zijn te vervalsen.
:::
