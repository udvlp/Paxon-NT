De convers is een conferentie in kanalen. PaxNet bevat een eigen convers-server volgens het protocol van ppconvers, die met die van andere
nodes kan worden verbonden.

## Beginnen {#start}

Aan de prompt van de node gaat `CONVERS 7` naar kanaal 7; zonder nummer naar kanaal 0. Geldig zijn 0 tot 32767.

![Kanaal 7 in de convers met deelnemers aan twee nodes](scene:convers)

- Tekst zonder `/` gaat naar iedereen op het kanaal.
- `/personal Anna, Voorbeeldstad` maakt naam en locatie bekend; de server onthoudt de tekst blijvend.
- `/quit` beëindigt de convers en leidt terug naar de prompt.

Commando’s kun je afkorten. De inactiviteitstime-out van de node geldt in de convers niet.

::: since 4.0.4070
De regels van de server beginnen met `*** `, in kleine letters en zonder punt, zoals aan de [prompt](page:paxnet-visitor#prompt). Bij
binnenkomst noemt hij het aantal deelnemers en het kanaal; bij het verlaten staat er `*** 73 de db0xyz`.

- `/help who` toont de regels van de hulp over een commando; de hulp schrijft de letters die volstaan in hoofdletters.
- `/mail` leidt rechtstreeks naar de [mailbox](page:paxnet-mailbox) van de node, als die er een heeft.
- Een regel die alleen uit `quit`, `bye`, `exit` of `help` bestaat, gaat niet naar het kanaal: de server noemt het commando met `/`.
:::

::: since 4.0.4069
Andere nodes en servers verbreken de verbinding met wie lang niets verzendt. Daarom stuurt Paxon in de convers 25 minuten na je laatste
eigen regel een lege regel, die de anderen niet zien en jij ook niet. In de chat van BPQ gebeurt dat niet.
:::

## Kanalen {#channels}

| Commando | Werking |
|---|---|
| `/channel 9` | gaat naar kanaal 9 of maakt het tot het actuele; de overige blijven bestaan |
| `/leave 9` | verlaat kanaal 9 |
| `/list` | kanalen met onderwerp en deelnemers |
| `/topic Antennes` | stelt het onderwerp in, `/topic @` wist het |
| `/invite dl2abc` | nodigt uit op het actuele kanaal |

## Deelnemers {#users}

| Commando | Uitvoer |
|---|---|
| `/who` | kanalen en deelnemers |
| `/who *` | deelnemers van het actuele kanaal, uitgebreid |
| `/who @db0abc` | deelnemers aan een server |
| `/online` | alle deelnemers, één per regel |
| `/whois dl2abc` | gegevens over een deelnemer |
| `/notify +dl2abc` | meldt als het station verschijnt |
| `/filter +dl3abc` | verbergt zijn bijdragen, met `-` weer zichtbaar |

## Berichten {#messages}

| Commando | Werking |
|---|---|
| `/msg dl2abc tekst` | privébericht |
| `/msg #9 tekst` | aan een ander kanaal waarop je zit |
| `/query dl2abc` | al het volgende alleen aan dit station, `/query` heft dat op |
| `/all tekst` | aan alle kanalen waarop je zit |
| `/me breekt af` | beschrijving van een handeling |
| `/away avondeten` | als afwezig melden, `/away` heft het op |

Privéberichten zijn alleen binnen de convers privé. Op de radio kan iedereen ze meelezen.

## Kanaalmodi {#modes}

Wie een kanaal vanaf 1 opent, is er operator van. `/mode` toont de modi, `/mode +pt` zet ze aan, `/mode -p` zet ze uit.

| Modus | Betekenis |
|---|---|
| `p` | toegang alleen op uitnodiging |
| `t` | alleen operators stellen het onderwerp in |
| `m` | alleen operators schrijven |
| `s` | nummer voor buitenstaanders verborgen |
| `i` | kanaal voor buitenstaanders onzichtbaar |
| `l` | alleen op deze server |

`/mode o dl2abc` benoemt nog een operator.

## Weergave {#display}

| Commando | Werking |
|---|---|
| `/width 0` | laat het afbreken van regels aan de terminal over, anders aantal kolommen |
| `/charset utf8` | tekenset: `iso`, `ibm`, `utf8` of `ascii`; bij Paxon past `iso` |
| `/verbose` | komen en gaan tonen of niet |

::: since 4.0.4070
`/width` en `/charset` gelden voor de hele node: aan de [prompt](page:paxnet-visitor#others) en in de mailbox heten ze `WIDTH` en
`CHARSET`.
:::

::: since 4.0.4066
Paxon toont de convers van elke node op dezelfde manier: de tekst van een bericht begint altijd na 10 tekens, ook op vervolgregels en
bij korte roepnamen.
:::

::: since 4.0.4069
Paxon toont je eigen regels zoals de server die van de anderen: met een dubbele punt achter de roepnaam of, zodra er een regel zonder komt,
zonder.
:::

## Netwerk en server {#net}

| Commando | Uitvoer |
|---|---|
| `/hosts` | servers in het netwerk met looptijd en aantal deelnemers |
| `/hosts db0def` | weg naar een server |
| `/links` | links van deze server |
| `/sysinfo db0abc` | gegevens van de beheerder |
| `/time`, `/uptime`, `/version` | tijd, looptijd en versie van de server |
| `/beep` | geluidssignaal om te testen |
| `/help` | lijst met commando’s |

Welke nummers in een netwerk gebruikelijk zijn, bepalen de beheerders ervan.
