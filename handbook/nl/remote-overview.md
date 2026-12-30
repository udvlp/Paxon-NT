Gebruik je Paxon op maar één computer, dan heb je dit deel niet nodig.

Paxon bestaat uit twee programma’s: de *core* (`paxon-core`) bedient apparaten en verbindingen, het *venster* (`paxon`) toont ze en neemt
invoer aan. Op één computer start het venster de core zelf. Bij bediening op afstand draait de core op de *radiocomputer* en het venster op
een andere computer, in dit deel de *laptop*.

![De core op de radiocomputer, het venster op de laptop](drawing:remote)

## Verdeling {#where}

| Functie | Plaats |
|---|---|
| apparaten, geluidskaart en PTT van de soundmodem | radiocomputer |
| roepnamen, kanalen, teksten, bakens, afstandscommando’s | radiocomputer |
| verbindingen, tekst van de uitvoervensters, monitor | radiocomputer |
| stationsdatabase, wachtwoorden, controle van PGP-handtekeningen | radiocomputer |
| ontvangstmap en onvolledige bestanden | radiocomputer |
| KISS- en AGWPE-server | radiocomputer |
| uiterlijk, taal van de bediening, vensterposities | laptop |
| geluiden en meldingen | laptop |
| invoervakken, per radiocomputer gescheiden | laptop |
| geheime PGP-sleutels, ondertekenen | laptop |
| opname van de monitor voor Wireshark | laptop |

De dialoogvensters zijn dezelfde als bij lokaal gebruik. **Extra › Instellingen** wijzigt dus de instellingen van de radiocomputer, behalve
uiterlijk, geluiden en meldingen.

## Wegen naar de radiocomputer {#ways}

| Situatie | Pagina |
|---|---|
| Beide computers in hetzelfde netwerk of rechtstreeks bereikbaar via VPN of HAMNET | [In het lokale netwerk](page:lan) |
| Radiocomputer achter NAT, geen port forwarding | [Via de relay](page:relay) |
| Computer zonder geïnstalleerde Paxon, alleen met een browser | [Het venster in de browser](page:browser) |
| Radiocomputer zonder grafische omgeving | [Server en Raspberry Pi](page:server) |
| Relay in eigen beheer | [Eigen relay](page:own-relay) |

LAN en relay sluiten elkaar niet uit: een toegang met adres en relay gebruikt het adres als dat bereikbaar is, anders de relay.

## Vereisten {#needs}

- Paxon NT op beide computers, zo mogelijk in dezelfde versie. Zie over verschillen [Versies](page:manage-access#versions).
- De core draait op de radiocomputer, ook als daar niemand is aangemeld of geen venster open is. De werkwijze leg je vast onder
  [Werken zonder venster](page:without-window).
- Een eigen sleutel voor elke computer die toegang krijgt.

Linux, macOS en Windows zijn vrij te combineren.

## Veiligheid {#security}

Standaard is de core alleen vanaf de eigen computer bereikbaar. Je stelt hem open in het dialoogvenster **Bereikbaar vanaf andere
computers**.

- Elke verbinding is met de sleutel van de computer end-to-end versleuteld, ook in het LAN en via de relay.
- Na vijf mislukte pogingen wijst de core het betreffende adres een minuut lang af.
- Een geblokkeerde sleutel is meteen ongeldig.

::: warning
Een sleutel geeft volledige toegang: zenden onder jouw roepnaam, alle instellingen en het lezen van elk bestand waar de core bij kan,
behalve sleutelbestanden. Beperkte toegang bestaat niet.
:::
