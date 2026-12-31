Onder **Extra › Instellingen › Teksten** staan de teksten die Paxon automatisch, op afstandscommando’s of op een toetsaanslag verzendt.

## Overzicht {#which}

| Tekst | Verzonden |
|---|---|
| **Begroeting** | nadat een inkomende verbinding tot stand is gekomen |
| **Begroeting (afwezig)** | in plaats daarvan, zolang er geen venster en geen Paxon Remote met Paxon verbonden is; leeg: **Begroeting** |
| **Afscheid (//Q)** | op `//quit` |
| **Info over het station (//I)** | op `//info`: gebruikelijk zijn standplaats, transceiver en antenne |
| **Nieuws (//NE)** | op `//news` |
| «Tekstblok 1» tot «Tekstblok 10» | met een [toetsaanslag](page:reading-writing#macros) |

Andere lege teksten worden niet verzonden; op `//info` en `//news` volgt dan een mededeling daarover.

Het invoerveld breekt lange regels alleen op het scherm af. Regeleinden en lege regels worden verzonden zoals ze met de Enter-toets zijn
ingevoerd.

## Plaatshouders {#placeholders}

`%n` staat voor de naam van het tegenstation uit de [stationsdatabase](page:stations), of anders voor de roepnaam, `%%` voor een
procentteken.

## Teksten per station {#per-station}

1. Kies onder **Extra › Stations** het station en de pagina **Teksten**.
2. Kies de tekst en vul de afwijkende versie in.
3. **Eerst standaardtekst verzenden** bepaalt of de algemene tekst voorafgaat of wordt vervangen.

## Tekens met accenten en lengte {#style}

Zonder andere instelling gaan teksten in Windows-1252 de lucht in. Terminals met een andere tekenset tonen tekens met accenten of
trema’s verkeerd; voor die terminals zijn gewone letters de veilige keuze.

Een scherm vol met 2000 tekens bezet het kanaal bij 1200 bit/s ongeveer 15 seconden, zonder bevestigingen en herhalingen. Houd
automatisch verzonden teksten daarom kort.
