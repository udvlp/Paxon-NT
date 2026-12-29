Mailboxen en digipeaters authenticeren gebruikers en sysops met challenge-responsemethoden, zodat het wachtwoord nooit leesbaar over de
radio gaat. Paxon berekent het antwoord uit het opgeslagen wachtwoord.

## Verloop {#how}

Na een commando als `priv` of `sys` zendt het tegenstation een challenge, hier volgens BayCom:

```
DB0ABC> 3 7 1 12 5
```

Gevraagd zijn de tekens op de posities 3, 7, 1, 12 en 5 van het wachtwoord. Paxon verzendt ze meteen, verstopt in een regel met
willekeurige tekens.

## Wachtwoord invoeren {#add}

1. Kies onder **Extra › Stations** het tegenstation.
2. Klik op de pagina **Wachtwoorden** op **Toevoegen**.
3. Kies de eigen roepnaam. De SSID telt niet mee.
4. Kies **Soort** en **Methode**.
5. Vul het wachtwoord in; hoofdletters, kleine letters en spaties zijn van belang.

![Een wachtwoord voor DB0XYZ](scene:station-password)

**Soort**
:   **Gebruiker** voor de aanmelding als gebruiker, **Sysop** voor die als beheerder. Is er maar één soort ingevuld, dan geldt het
    wachtwoord voor beide.

**Methode**
:   Bepaald door het tegenstation:

| Methode | Challenge |
|---|---|
| `BayCom` | vijf posities in het wachtwoord |
| `MD5` | tekenreeks tussen vierkante haken: `[1234567890]`; het antwoord is de MD5-hash van tekenreeks en wachtwoord |
| `DieBox` | datum en tijd van de laatste aanmelding; het wachtwoord is een tabel van 1620 tekens |

::: since 4.0.4067
De methode `Winlink` is de aanmelding in terminalbedrijf bij een RMS-gateway. Na `login` zendt de gateway drie posities in het wachtwoord,
elk als een cijfer:

```
Login [718]:
```

Paxon antwoordt met de tekens op de posities 7, 1 en 8 en drie willekeurige tekens, alle in willekeurige volgorde. Vul het wachtwoord van het
Winlink-account in bij elke gateway die je gebruikt; de **Soort** maakt niet uit.

De regel `;PQ:` in de begroeting van de gateway is bedoeld voor mailprogramma’s als Winlink Express. Paxon beantwoordt die niet.
:::

## Tijdvenster van het antwoord {#when}

Paxon antwoordt alleen in de eerste 20 regels na het tot stand komen van de verbinding en in de drie regels na een eigen commando: `sys`,
`sysop`, `priv`, `pw`, `password`, `passwd`, `login` of `//sys`. Een tegenstation kan dus niet op elk willekeurig moment antwoorden
opvragen.

## Problemen oplossen {#trouble}

Paxon antwoordt niet
:   Het wachtwoord moet bij de roepnaam van het tegenstation uit de statusbalk staan en voor de eigen roepnaam die je op dat moment
    gebruikt.

Het tegenstation wijst af
:   Controleer de methode en de exacte schrijfwijze van het wachtwoord.

::: warning
De wachtwoorden staan onversleuteld in de stationsdatabase. Geef dit bestand niet door. In een [reservekopie](page:backup) komen ze
alleen op verzoek en versleuteld.
:::
