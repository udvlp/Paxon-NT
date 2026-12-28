De sysop wijzigt de instellingen van de node aan de prompt, ook via de radio. De commando’s komen grotendeels overeen met die van FlexNet.

## Wachtwoord {#password}

Vul onder **Extra › PaxNet** een **Sysop-wachtwoord** van minstens 20 tekens in, liever meer dan 40 willekeurige tekens. Een korter
wachtwoord schakelt de toegang van buitenaf uit. Via de radio kun je het niet wijzigen.

## Aanmelding {#login}

```
=>sysop
DB0XYZ> 6 9 7 23 16
```

De getallen zijn posities in het wachtwoord, geteld vanaf 1. Het antwoord bevat de tekens op deze plaatsen in deze volgorde en zonder
spaties; ervoor en erachter mag willekeurige tekst staan, de regel mag hoogstens 80 tekens lang zijn. Als het lukt antwoordt de node met
`*** ok`, anders verschijnt alleen de prompt. Of de aanmelding nog geldt, toont `MODE`.

Paxon beantwoordt de vraag zelf als voor het station een wachtwoord van de soort **Sysop** met de methode `BayCom` is ingevuld, zie
[Wachtwoorden](page:passwords).

Na drie foute antwoorden is het station op deze poort 60 minuten geblokkeerd. `*** not possible` betekent blokkering of een ontbrekend
wachtwoord. De aanmelding geldt tot het einde van de verbinding.

::: warning
Alles wat wordt overgedragen, kan worden meegelezen. Elke aanmelding geeft vijf tekens van het wachtwoord prijs, en roepnamen van afzenders
kunnen worden vervalst. Na de aanmelding geldt alles op deze verbinding als afkomstig van de sysop: wie onder dezelfde roepnaam zendt, kan
commando’s binnensmokkelen. Gebruik een lang, willekeurig wachtwoord alleen voor deze node en vervang het na veel aanmeldingen.
:::

## Beheerder aan de computer {#local}

Via het kanaal «PaxNet» in het dialoogvenster **Verbinden** en met `paxon-core --node` ben je zonder wachtwoord sysop. Wijzigingen gelden
hier meteen en zonder bevestiging.

## Commando’s {#commands}

| Commando | Werking |
|---|---|
| `MY DB0XYZ 0 9` | roepnaam en SSID-bereik |
| `L 2 DB0ABC` | buur invoeren, regel zoals op de pagina [Buren](page:paxnet-neighbours#add) |
| `L - 2 DB0ABC` | buur verwijderen |
| `MODE` | poorten met eigenschappen en TX-delay |
| `MODE 1 +mk` | eigenschappen van poort 1 opnieuw vastleggen; wat niet is genoemd, is uit |
| `P N 2 5` | poort 5 krijgt nummer 2 |
| `P I 30` | minuten tot de disconnect van inactieve gebruikers, zoals `SET TIMEOUT` |
| `P T 25 1` | TX-delay van poort 1, in 10 ms |
| `SET ALIAS GIESS` | alias in NET/ROM |
| `SET HORIZON 3000` | horizon, net zo `NODES`, `CONNECTS`, `TIMEOUT` |
| `READ I` | tekst of lijst weergeven |
| `WRITE I` | tekst of lijst vervangen |
| `KILL 12` | verbinding verbreken, nummer uit `USERS` |
| `RESET 2 DB0ABC` | link naar de buur opnieuw opbouwen |
| `OK` | wijzigingen op proef overnemen |

`H` toont na de aanmelding ook deze commando’s.

Tekens voor `MODE`: `+` PaxNet op de poort aan, `-` uit, `a` FlexNet-buren zelf vinden, `m` DAMA-master, `n` `NODES`, `k` alleen nodes, `p`
alleen voor PaxNet.

Na `P T` start de poort na 20 seconden opnieuw; zijn verbindingen eindigen daarbij.

::: since 4.0.4060
| Commando | Werking |
|---|---|
| `MONITOR` | toont de frames van alle poorten tot een lege regel |
| `MONITOR 1 DL*` | alleen poort 1 en alleen roepnamen die bij het patroon passen; meer poorten kan ook |

`TRACE` doet hetzelfde. De node toont de frames van je eigen verbinding niet, omdat elke regel nieuwe frames zou veroorzaken. Via NET/ROM zie je
de links tussen NET/ROM-nodes niet. Houdt de link het niet bij, dan vervallen er regels: `*** 12 frames lost`.
:::

::: since 4.0.4065
| Commando | Werking |
|---|---|
| `PING 1:DB0ABC` | vijf TEST-frames naar een station en de tijd van de antwoorden in ms, tot er een regel wordt ingevoerd; zonder poort kiest de node de weg zoals bij `CONNECT` |
:::

## Teksten en lijsten {#texts}

| Aanduiding | Inhoud |
|---|---|
| `C` | begroeting |
| `I`, `A`, `H` | antwoorden op `INFO`, `AKTUELL`, `HELP` |
| `B` | bakens |
| `S` | zoekwegen voor `FIND` |
| `T` | kanalen op één zender |
| `V` | partners van de convers |
| `X` | blokkering |

::: since 4.0.4060
`M` staat voor de [eigen commando’s](page:paxnet-setup#commands) van de node. Wijzigingen gelden meteen.
:::

`WRITE` neemt regels aan tot `/EX` volgt. `/AB` verwerpt de invoer. Een tekst mag 8000 tekens lang zijn.

## Wijzigingen op proef {#trial}

Wat de sysop zou kunnen buitensluiten, geldt via de radio eerst 10 minuten:

```
=>l 1 db0def >
*** ok, on trial for 10 min: connect anew and enter SYSOP and OK to keep it
```

1. Verbreek de verbinding en connect de node opnieuw.
2. Meld je aan met `SYSOP`.
3. Voer `OK` in; het antwoord is `*** kept`.

Zonder `OK` herstelt PaxNet na afloop de oude toestand. Meteen gelden `SET TIMEOUT`, teksten, bakens, zoekwegen en convers-partners.

## Logbestand {#log}

Aanmeldingen en wijzigingen staan met roepnaam in het logbestand `paxon-core.log`.
