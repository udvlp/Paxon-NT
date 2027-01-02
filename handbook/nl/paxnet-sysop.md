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
| `COMMIT` | wijzigingen op proef overnemen (t/m 4.0.4073 `OK`) |

`H` toont na de aanmelding ook deze commando’s.

Tekens voor `MODE`: `+` PaxNet op de poort aan, `-` uit, `a` FlexNet-buren zelf vinden, `m` DAMA-master, `n` `NODES`, `k` alleen nodes, `p`
alleen voor PaxNet.

::: since 4.0.4066
Op kanalen met de eigenschap [alleen toegang](page:paxnet-ports#access) gelden alleen `+` en `-`.
:::

Na `P T` start de poort opnieuw; zijn verbindingen eindigen daarbij.

Een poort waarover je verbonden bent, start pas 10 seconden na het antwoord opnieuw of verdwijnt dan pas, zodat het je nog bereikt; elke
andere meteen (tot en met 4.0.4074 elke werkende poort na 20 seconden). Kom je via NET/ROM, dan wacht elke werkende poort.

::: since 4.0.4060
| Commando | Werking |
|---|---|
| `MONITOR` | toont de frames van alle poorten tot een lege regel |
| `MONITOR 1 DL*` | alleen poort 1 en alleen roepnamen die bij het patroon passen; meer poorten kan ook |

`TRACE` doet hetzelfde. De node toont de frames van je eigen verbinding en die van de verbindingen van andere sysops die ook `MONITOR`
gebruiken, ook op een andere node op de frequentie, niet, omdat elke regel nieuwe frames zou veroorzaken. Via NET/ROM zie je de links tussen
NET/ROM-nodes niet. Houdt de link het niet bij, dan vervallen er regels: `*** 12 frames lost`.
:::

::: since 4.0.4065
| Commando | Werking |
|---|---|
| `PING 1:DB0ABC` | vijf TEST-frames naar een station en de tijd van de antwoorden in ms, tot er een regel wordt ingevoerd; zonder poort kiest de node de weg zoals bij `CONNECT` |
| `CAL 2 5` | poort 2 zendt 5 minuten lang een testsignaal uit om de zwaai in te stellen, zonder getal één minuut, hoogstens 60; `CAL 2 0` beëindigt het |
| `TALK * Herstart om 20 uur` | stuurt iedereen aan de prompt en in de convers een regel |
| `STAT R` | zet de tellers van `STAT` en `PARMS` op nul; `STAT` toont daarna sinds wanneer ze lopen |
| `P P 63 1` | persistentie van poort 1, 0 tot 255 |
| `P W 10 1` | slottime van poort 1, in 10 ms |
| `RESET 2` | sluit poort 2 en opent hem opnieuw, bijvoorbeeld als de TNC hangt |
| `MODE` | toont ook persistentie, slottime en toestand: `ok`, `starting`, `down` met de duur van de storing of de tijd tot de herstart |

`CAL` is beschikbaar bij 6PACK, SRP, PR430 en de soundmodem, die afwisselend `Mark` en `Space` uitzendt, zie
[Kalibreren](page:devices#calibrate). Verbindingen op de poort rusten intussen, ook die van jezelf.

Wat voor `P T` geldt, geldt ook voor `P P` en `P W`. Ook `RESET 2` beëindigt de verbindingen van de poort. Is die poort je enige weg naar de
node, dan sluit een mislukte herstart je buiten.
:::

::: since 4.0.4074
`P T`, `P P` en `P W` werken meteen en zonder herstart; de verbindingen blijven behouden. Alleen een AATiS-modem en een TNC met IPKISS
starten opnieuw.

| Commando | Werking |
|---|---|
| `ATTACH 16 AXUDP 192.0.2.1 L1234 D2345 DB0ABC` | poort 16 via AXUDP naar dit adres: eigen UDP-poort 1234, daar 2345, naam DB0ABC |
| `ATTACH 17 AXIP node.example.org` | poort 17 via AXIP |
| `ATTACH 18 IPKISS 192.0.2.9` | poort 18 via IPKISS naar een TNC; gevolgd door `AXIP`: rechtstreeks over IP, door `NOCRC`: de TNC zendt geen controlesom |
| `ATTACH 3 6PACK /dev/ttyUSB0 38400 K1 2m` | poort 3 met een 6PACK-TNC aan deze seriële poort: 38400 baud, TNC 1 in de ring, naam 2m |
| `ATTACH 4 KISS COM3 9600` | poort 4 met een KISS-TNC |
| `ATTACH 5 DIREWOLF localhost` | poort 5 via Direwolf op dezelfde computer |
| `ATTACH` | de poorten die `ATTACH` kan aanmaken, elk als regel om in te typen |
| `ATTACH ?` | seriële poorten van de computer en de poorten daaraan |
| `DETACH 16` | verwijdert poort 16 |

| Apparaat | Opties na de seriële poort of het adres |
|---|---|
| `6PACK`, `SRP` | baudrate, `K`: nummer van de TNC in de ring |
| `KISS` | baudrate, `K`: KISS-poort, `SMACK`, `RMNC` of `NOCRC`: controlesom |
| `TNC7MULTI` | baudrate, `R`: snelheid op het kanaal |
| `PR430` | geen |
| `AATIS` | in plaats van de seriële poort `AS296` of `AS607`, mag ontbreken; baudrate op het kanaal |
| `DIREWOLF`, `AGWPE` | `D`: TCP-poort, `K`: radiokanaal |

De opties en de naam mogen ontbreken; de UDP-poorten zijn dan 10093 bij AXUDP en 93 bij IPKISS. Is het nummer al bezet, dan krijgt de poort
de nieuwe waarden en behoudt hij de niet genoemde, zijn nummer en zijn buren. Een nieuwe poort werkt meteen. Een werkende poort start
opnieuw of verdwijnt; zijn verbindingen eindigen daarbij. Via de radio gelden beide commando’s eerst [op proef](page:paxnet-sysop#trial). Na
`DETACH` blijven de buren voor het nummer ingevoerd; `L -` verwijdert ze.

Onder Linux heeft de service voor AXIP en IPKISS [rechten](page:paxnet-headless#rights) nodig, die alleen op de computer worden toegekend.
Stel ze in vóór de eerste `ATTACH`: zonder die rechten is de poort wel ingevoerd, maar werkt hij niet, en toont `MODE` `down`.

Een volgende TNC in dezelfde ring, of een andere KISS-poort van dezelfde TNC, neemt de baudrate en de overige waarden over van de eerste.
TXDELAY, persistentie en slottime stel je in met `P T`, `P P` en `P W`. De soundmodem, hostmode-TNC’s, PACTOR-modems, FlexNet en AXUDP voor
gebruikers stel je in op de computer.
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

::: since 4.0.4069
`R` bevat de rubrieken van de [mailbox](page:paxnet-mailbox#setup), per regel `naam [dagen] [S] beschrijving`. Wijzigingen gelden meteen.
:::

`WRITE` neemt regels aan tot `/EX` volgt. `/AB` verwerpt de invoer. Een tekst mag 8000 tekens lang zijn.

## Wijzigingen op proef {#trial}

Wat de sysop zou kunnen buitensluiten, geldt via de radio eerst 10 minuten:

```
=>l 1 db0def >
*** ok, on trial for 10 min: reconnect and enter SYSOP and COMMIT to keep it
```

1. Verbreek de verbinding en connect de node opnieuw.
2. Meld je aan met `SYSOP`.
3. Voer `COMMIT` (t/m 4.0.4073 `OK`) in; het antwoord is `*** kept`.

Zonder `COMMIT` herstelt PaxNet na afloop de oude toestand. Meteen gelden `SET TIMEOUT`, teksten, bakens, zoekwegen en convers-partners.

::: since 4.0.4074
| Commando | Werking |
|---|---|
| `PENDING` | toont de wijzigingen op proef als regels om in te typen, met de roepnaam van de sysop, en de resterende tijd |
| `ROLLBACK` | herstelt meteen de oude toestand, ook zonder nieuwe verbinding |

Moet voor `ROLLBACK` de poort waarover je verbonden bent opnieuw starten of verdwijnen, dan gebeurt dat na 10 s; tot dan neemt PaxNet geen
wijzigingen op proef aan.
:::

## Logbestand {#log}

Aanmeldingen en wijzigingen staan met roepnaam in het logbestand `paxon-core.log`.
