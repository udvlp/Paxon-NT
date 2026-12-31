Een *relay* bemiddelt tussen computers die elkaar niet rechtstreeks bereiken, bijvoorbeeld achter NAT, CGNAT of in het mobiele netwerk.
Radiocomputer en laptop maken beide een uitgaande verbinding met de relay; port forwarding, DynDNS en VPN zijn niet nodig. In hetzelfde
netwerk is de [rechtstreekse weg](page:lan) genoeg.

![Radiocomputer en laptop maken een uitgaande verbinding met de relay](drawing:relay)

## Vereisten {#needs}

- Paxon draait op de radiocomputer; zie [Werken zonder venster](page:without-window).
- Beide netwerken laten uitgaand HTTPS (TCP-poort 443) toe.
- De core meldt zich pas bij de relay aan als je dat uitdrukkelijk inschakelt.

## Radiocomputer instellen {#radio-computer}

1. Klik rechts in de menubalk op de naam van de computer en kies **Bereikbaar vanaf andere computers**.
2. Zet op de pagina **Toegang** de optie **Ook via het internet (relay)** aan en klik op **Toepassen**.
3. Wacht tot «Aangemeld bij de relay» met de *relay-ID* verschijnt.
4. Klik op **Computer toestaan**, geef een naam op en klik op **Toestaan**.
5. Breng de toegangsregel over naar de laptop.

![De pagina «Toegang» met ingeschakelde relay](scene:relay)

Standaard is de openbare relay `wss://relay.paxon.app` ingesteld. Een ander adres, bijvoorbeeld dat van een
[eigen relay](page:own-relay), vul je in na een klik op **Meer**.

::: tip
Schakel de relay in vóór het toestaan. De toegangsregel bevat dan relay en ID; bij eerder gegeven toegang ontbreken ze.
:::

## Laptop instellen {#laptop}

1. Klik rechts in de menubalk op de naam van de computer en kies **Andere computer toevoegen**.
2. Plak de toegangsregel of kies met **QR-afbeelding** een afbeelding van de code.
3. Geef een korte naam op en klik op **OK**.

Staat de laptop soms in hetzelfde netwerk, vul dan onder **Handmatig** ook het lokale adres in. Paxon probeert eerst het adres, dan de
relay.

Bij toegang van vóór het inschakelen kun je **Relay** en **Relay-ID** ook onder **Handmatig** aanvullen; zie
[Toegang wijzigen](page:manage-access#change).

Zonder installatie op de laptop volstaat een browser; zie [Het venster in de browser](page:browser).

## Privacy {#privacy}

De verbinding is tussen venster en core versleuteld. De relay kent geen sleutels en kan geen roepnamen, teksten of bestanden lezen. Hij
verwerkt:

- de IP-adressen van beide computers,
- de relay-ID,
- aan- en afmelding, begin en duur van de sessies en de hoeveelheid gegevens,
- naam en versie van de programma’s aan beide kanten en of ze uit een uitgave van Paxon komen.

Wie de relay-ID kent, kan vaststellen of de core is aangemeld, maar hem zonder sleutel niet bereiken. Bijzonderheden over de openbare relay
staan in de [privacyverklaring](https://paxon.app/nl/privacy.html#relay) ervan.

## Limieten van de openbare relay {#limits}

| Grootheid | Limiet |
|---|---|
| Gelijktijdige sessies per core | 8 |
| Datasnelheid per sessie en richting | 256 kbit/s |
| Hoeveelheid gegevens per core en dag (UTC) | 200 MB |

Voor packet radio is dat genoeg; voor grote bestandsoverdrachten tussen de computers is de rechtstreekse weg beter.

## Problemen oplossen {#trouble}

«Niet aangemeld bij de relay»
:   De melding noemt de reden. Controleer internettoegang, DNS en het adres van de relay; dat begint met `wss://`. De core herhaalt de
    aanmelding zelf.

«De andere computer is niet bereikbaar»
:   De radiocomputer is niet bij de relay aangemeld of staat uit. Zonder werkwijze voor de achtergrond stopt Paxon daar met het laatste
    venster.

«De relay-ID is ongeldig»
:   De ID telt 26 tekens. Neem hem over uit het dialoogvenster **Bereikbaar vanaf andere computers** van de radiocomputer.
