Deze pagina beschrijft PaxNet vanuit een gebruiker gezien. De commando’s volgen het voorbeeld van FlexNet.

## Connect en prompt {#prompt}

Connect de node zoals elk station. Hij meldt zich met versie, begroeting en de prompt `=>`.

![Een gebruiker aan de prompt van PaxNet, verder naar DB0DEF](scene:paxnet-prompt)

Commando’s kun je afkorten, hoofdletters en kleine letters maken niet uit. Bij meer mogelijkheden geldt: `C` = `CONNECT`, `D` =
`DESTINATIONS`, `M` = `MAILBOX`, `MY` = `MYCALL`, `MH` = `MHEARD`, `S` = `STAT`. Een lege regel brengt de prompt terug.

::: since 4.0.4070
De prompt, de [convers](page:convers) en de [mailbox](page:paxnet-mailbox) antwoorden in dezelfde vorm:

- Meldingen beginnen met `*** `, in kleine letters en zonder punt. Een syntaxfout noemt de schrijfwijze,
  `*** usage: CONVERS [channel]`, een onbekend woord verwijst naar de hulp: `*** unknown command XYZ, H for help`.
- Voor elke prompt staat een lege regel, en antwoorden van meerdere regels staan tussen lege regels.
- Wat ongevraagd komt (`TALK`, nieuwe post, een laat antwoord van `FIND`) staat apart tussen lege regels; daarna volgt de prompt opnieuw.
- Tijdstippen luiden `24.12.26 14:05`, duren `5m`, `4h05m` of `3d04h`.
- `HELP` schrijft van elk commando de letters die volstaan in hoofdletters: `MHeard`, `SETSearch`.
- Een lege regel breekt een uitvoer af die nog loopt.

De woorden van de andere delen gelden hier ook, voluit geschreven: `BYE` en `EXIT` als `QUIT`, `MSG` als `TALK`, `WHO` als `USERS`. Een
`/` voor een commando stoort niet: `/quit`, `/help`, `/who`.
:::

## Verder verbinden {#connect}

| Invoer | Werking |
|---|---|
| `C DB0DEF` | connect naar DB0DEF, PaxNet kiest de weg |
| `C DB0DEF-5` | met SSID |
| `C 2:DL2ABC` | rechtstreeks op poort 2 |
| `C 2:DL2ABC DB0DIG` | op poort 2 via de digipeater DB0DIG |
| `C GIESS` | NET/ROM-node via zijn alias |
| `C -8` | dezelfde roepnaam als de node, SSID 8 |

::: since 4.0.4060
De beheerder kan [eigen commando’s](page:paxnet-setup#commands) aanmaken die met een bepaald station verbinden, bijvoorbeeld `DX` met het
DX-cluster. `HELP` noemt ze.
:::

Zonder poort zoekt PaxNet de weg in deze volgorde: doelen van FlexNet, nodes van NET/ROM, ten slotte gehoorde stations.

Tijdens `link setup...` breekt elke invoer de opbouw af. Verbreekt het doel de verbinding, dan ben je weer aan de prompt:

```
=>c db0net
link setup...
*** connected to DB0NET
...
*** reconnected to DB0XYZ

=>
```

| Melding | Oorzaak |
|---|---|
| `*** failure with` | geen antwoord van het doel |
| `*** busy from` | doel wijst de connect af |
| `*** can't route` | geen weg bekend |
| `*** no such port` | poortnummer onbekend, zie `PARMS` |
| `*** loop detected` | doel is de node zelf, de eigen roepnaam, of de weg leidt terug |
| `*** too many digis` | meer dan zes digipeaters; twee van de acht velden gebruikt de node |
| `Link failure with` | de verbinding met het doel is weggevallen |

## Doelen en wegen {#destinations}

| Commando | Uitvoer |
|---|---|
| `DEST` | alle doelen van FlexNet met SSID-bereik en looptijd in 1/10 s |
| `DEST DB0*` | selectie, `*` en `?` als jokertekens |
| `DEST < DB0ABC` | doelen via de buur DB0ABC |
| `DEST DB0DEF` | looptijd en weg naar DB0DEF |
| `DEST DB0DEF *` | looptijd via elke buur |
| `DEST > DB0DEF` | weg met de looptijden van de deeltrajecten |
| `NODES` | nodes van NET/ROM; met `*` uitgebreid |
| `NODES DB0NET` | weg naar een node en terug |
| `LINKS` | buren met protocol, aantal doelen, kosten, looptijd en toestand |

```
=>dest db0def
*** DB0DEF (0-3) T=2
*** route: DB0XYZ DB0ABC DB0DEF
```

De weg komt kort na de eerste regel binnen, omdat de nodes onderweg hem aanvullen.

## Stations vinden {#stations}

| Commando | Uitvoer |
|---|---|
| `MHEARD` | laatst gehoorde stations, hoogstens 25 |
| `MHEARD 1 DL*` | alleen poort 1, alleen passende roepnamen |
| `USERS` | verbindingen via de node |
| `FIND DL2ABC` | zoekt een station |

`FIND` kijkt eerst bij de verbindingen van de node, in de convers en bij de bestemmingen: `*** DL2ABC is connected on port 19`. Is het station
daar niet te vinden, dan roept de node het hoogstens 35 seconden lang via zijn zoekwegen. Het antwoord noemt de poort en
de digipeater waaraan het station zit, `*** DL2ABC found on port 1 via DB0ABC`, of wanneer het het laatst is gehoord. Een lege regel beëindigt
het zoeken.

::: since 4.0.4061
De convers toont stations zonder SSID. Met SSID, `FIND DL2ABC-7`, zoekt de node daarom verder en noemt hij de convers pas als hij het
station niet vindt: `*** DL2ABC-7 not found, DL2ABC is in the convers at db0abc`.
:::

::: since 4.0.4060
| Commando | Uitvoer |
|---|---|
| `SETSEARCH` | zoekwegen van `FIND`; de sysop wijzigt ze met `WRITE S` |
:::

::: since 4.0.4064
| Commando | Uitvoer |
|---|---|
| `FIND DL2ABC DB0ABC` | zoekt het station alleen bij DB0ABC; de node vindt de weg erheen zoals bij `CONNECT` |
:::

## Overige commando’s {#others}

| Commando | Uitvoer |
|---|---|
| `CONVERS 7` | gaat naar de [convers](page:convers), hier op kanaal 7 |
| `INFO`, `AKTUELL` | teksten van de beheerder |
| `PARMS` | poorten met namen, soort, verbindingen, frames en hoeveelheid gegevens |
| `STAT` | looptijd en tellers van de node |
| `BEACONS` | bakens van de node |
| `MYCALL` | roepnaam van de node |
| `VERSION` | versie, systeem en copyright |
| `SYSOP` | aanmelding van de [sysop](page:paxnet-sysop) |
| `HELP` | lijst met commando’s of tekst van de beheerder |
| `QUIT` | disconnect |

::: since 4.0.4063
| Commando | Uitvoer |
|---|---|
| `HELP FIND` | details van een commando, in het Engels; ook afgekort (`H F`) en voor de eigen commando’s van de beheerder |

De node legt de commando’s van de sysop pas na de aanmelding uit.
:::

::: since 4.0.4065
| Commando | Uitvoer |
|---|---|
| `LINKS *` | hoelang elke link staat en de laatste 16 looptijden ervan in 1/10 s, de nieuwste eerst |
| `PARMS` | toont bij een uitgevallen poort `down` in plaats van het aantal verbindingen |
| `PARMS *` | I-frames per poort: verzonden en herhaald, aandeel zonder herhaling, ontvangen en opnieuw ontvangen, weggevallen links |
| `TALK DL2ABC Hallo` | stuurt DL2ABC een regel; zonder SSID naar elke SSID |

`TALK` bereikt stations aan de prompt en in de convers. Een station dat verder verbonden is, krijgt niets, zodat de regel geen gegevens
verstoort.
:::

::: since 4.0.4069
| Commando | Uitvoer |
|---|---|
| `MAILBOX` | leidt naar de [mailbox](page:paxnet-mailbox) van de node, net als `BBS` |

Is ze uitgeschakeld, dan antwoordt de node met `*** unknown command`.
:::

::: since 4.0.4070
| Commando | Werking |
|---|---|
| `WIDTH 40` | kolommen van je scherm; onder 80 breekt de node zijn antwoorden af bij spaties, met `0` nooit |
| `CHARSET utf8` | tekenset van je scherm: `iso`, `ibm`, `utf8` of `ascii`; daarin komen de regels van `TALK` aan |

Zonder waarde tonen beide wat geldt, `SET` toont ze allebei. Ze gelden ook in de [convers](page:convers#display) en voor de lijsten van de
[mailbox](page:paxnet-mailbox#others); de node onthoudt ze per roepnaam.

`TALK` komt aan als `*** talk from DL2ABC: Hallo`. De node neemt afscheid met `73 de DB0XYZ`.
:::

::: since 4.0.4074
| Commando | Werking |
|---|---|
| `LOGIN` | aanmelding met wachtwoord op een poort die dat vraagt, bijvoorbeeld bij de [AXUDP-gebruikerstoegang](page:paxnet-ports#login) |

Tot dan antwoordt de node daar op `CONNECT`, `CONVERS`, `MAILBOX`, `TALK`, `FIND`, `WIDTH`, `CHARSET`, `SYSOP` en de eigen commando’s van de
beheerder met `*** LOGIN first`. Het wachtwoord krijg je van de sysop. De vraag is die van [`SYSOP`](page:paxnet-sysop#login); Paxon beantwoordt
haar zelf als voor de node een wachtwoord van de soort **Gebruiker** met de methode `BayCom` is ingevoerd, zie
[Wachtwoorden](page:passwords).
:::

Zonder verkeer verbreekt de node na de ingestelde tijd, standaard nooit, met `*** timeout`.
