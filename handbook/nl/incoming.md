Paxon neemt verbindingen naar alle eigen roepnamen aan. Deze pagina beschrijft het verloop, het filteren op roepnaam en de begroeting.

## Verloop {#what-happens}

Een inkomende verbinding bezet het eerstvolgende vrije kanaal. Paxon speelt het ingestelde geluid af, toont op de achtergrond een
melding en verzendt de begroeting.

Is er geen kanaal vrij, dan laat Paxon dat het roepende station weten en verbreekt de verbinding. Uitgaande verbindingen hebben ook een
vrij kanaal nodig; het aantal kanalen staat onder **Extra › Instellingen › Algemeen**.

## Accepteren, negeren, weigeren {#firewall}

Op dezelfde pagina bepaalt **Inkomende verbindingen** in het deel **Firewall** het algemene gedrag:

![De pagina «Algemeen» van de instellingen](scene:incoming)

| Instelling | Gedrag |
|---|---|
| **accepteren** | de verbinding wordt aangenomen (standaard) |
| **negeren** | geen antwoord; het roepende station loopt in zijn time-out |
| **weigeren** | antwoord met `DM`, het roepende station krijgt «Bezet» |

Er wordt uitsluitend op roepnaam gefilterd, onafhankelijk van de firewall van het besturingssysteem.

## Uitzonderingen voor afzonderlijke stations {#per-station}

Een vermelding in de stationsdatabase gaat voor de algemene instelling.

1. Kies onder **Extra › Stations** het station of voeg het toe met **Toevoegen**.
2. Zet op de pagina **Algemeen** de optie **Firewall** aan.
3. Kies daaronder het gedrag.

Een vermelding zonder SSID geldt voor alle SSID’s die geen eigen vermelding hebben. Zo kun je bijvoorbeeld in het algemeen weigeren en
alleen gekozen stations toelaten.

## Begroeting {#greeting}

De tekst **Begroeting** onder **Extra › Instellingen › Teksten** wordt verzonden zodra de verbinding staat. `%n` staat voor de naam uit
de [stationsdatabase](page:stations), of anders voor de roepnaam.

```
Hello %n, this is Anna in Example Town, JO40. Ring me with //ring
```

**Begroeting (afwezig)** wordt verzonden zolang Paxon op de achtergrond draait en er geen venster, ook niet op een andere computer, en
geen Paxon Remote verbonden is. Is de tekst leeg, dan geldt ook dan de normale begroeting.

## Afstandsbediening {#remote}

Met commando’s als `//help` of `//ring` kan het roepende station informatie opvragen of je naar de computer roepen. Welke commando’s zijn
toegestaan, staat onder [Afstandscommando’s](page:remote-commands).

::: tip
Een eigen geluid voor een bepaald station stel je in onder **Extra › Stations** op de pagina **Geluiden**.
:::
