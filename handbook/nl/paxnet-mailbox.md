::: since 4.0.4069
PaxNet heeft een eigen mailbox. Die is lokaal: berichten blijven bij de node, store and forward is er niet. De bediening volgt DieBox, de
teksten zijn Engels. Een andere mailbox kun je eveneens [aansluiten](page:paxnet-local), ook ernaast.
:::

## Toegang {#enter}

`MAILBOX` aan de prompt van de node leidt naar de mailbox, kort `M` of `MAIL`, `BBS` ook. Heeft ze een eigen SSID, dan volstaat een connect daarheen, aan de prompt
`C -7`.

```
=>mail

DB0XYZ Mailbox  Logins: 12
Hello Tom, last login 28.12.26 19:40
1 new message for you, 1 on boards

() DL1ABC de DB0XYZ>c

    #  Call   File    Nr. Date     @MBX   Bytes #LT Title
    1  DL2XYZ > ALL.....1 30.12.26 DB0XYZ  1204 090 Nieuwe antenne
    2  DL2XYZ > DL1ABC..4 30.12.26 DB0XYZ   412 180 Afspraak vrijdag

() DL1ABC de DB0XYZ>r dl1abc 4
```

Wacht er post, dan meldt de node dat bij de connect en, zolang je aan de prompt bent, bij elk nieuw bericht:
`*** 1 new message for you, MAIL shows it`

- De eerste letter van een commando volstaat, `;` scheidt meerdere commando’s in één regel.
- Een lege regel breekt lange uitvoer af.
- Paxon herkent de lijsten: berichten zijn daarin te [markeren](page:mailbox#mark).

## Lezen {#read}

| Commando | Werking |
|---|---|
| `CHECK` | wat er nieuw is sinds de laatste `QUIT`, het nieuwste eerst |
| `C 10`, `C 2-`, `C 3-7` | geteld vanaf het nieuwste bericht, hoogstens 50 regels |
| `C < antenne` | met deze tekst in afzender, rubriek of titel |
| `LIST` | berichten aan jou of in de huidige rubriek |
| `L ALL 20-` | rubriek ALL vanaf nummer 20 |
| `L ALL < tekst` | met deze tekst in afzender of titel; `L ALL + < tekst` zoekt in de berichten zelf |
| `READ` | alle berichten aan jou of in de huidige rubriek |
| `R ALL 12` | nummer 12 van de rubriek ALL; met `+` erachter met alle gegevens, met `&2000` vanaf byte 2000 |
| `DIR` | rubrieken met levensduur in dagen; `DIR ALL` toont het aantal berichten, `DIR INFO` de beschrijvingen |

`LIST`, `READ` en `ERASE` maken de genoemde rubriek tot de huidige; die staat dan tussen haakjes in de prompt, en `R 3-5` volstaat. Bereiken
zijn `7`, `3-9`, `20-` en `-5`.

## Schrijven {#send}

| Commando | Werking |
|---|---|
| `S DL1ABC Afspraak vrijdag` | `SEND`: persoonlijk bericht aan DL1ABC |
| `S ALL Nieuwe antenne` | bericht aan iedereen in de rubriek ALL |
| `S ALL #7 Velddag` | hetzelfde, hoogstens 7 dagen lang |
| `REPLY` | antwoord aan de afzender van het laatst gelezen bericht; `REP ALL 12` beantwoordt dat bericht |
| `ERASE` | wist alle berichten aan jou of je eigen berichten in de huidige rubriek; `E ALL 12` alleen dit |
| `UNERASE` | haalt terug wat je sinds de laatste opruimbeurt hebt gewist |
| `T ALL 12 > TEKOOP` | `TRANSFER`: verplaatst een eigen bericht naar een andere rubriek of naar een roepnaam |

Zonder titel vraagt de mailbox ernaar. De tekst eindigt met Ctrl+Z of met een regel waarin alleen `***END` staat. Hij is pas opgeslagen als de
mailbox dat meldt: `Message stored: DL1ABC 4, 412 bytes.` Valt de verbinding eerder weg, dan is het bericht verloren.

In plaats van de tekst neemt de mailbox een bestand met AutoBIN aan en geeft het bij het lezen op dezelfde manier uit, zie
[Bestanden verzenden](page:send-files). `7Plus` gaat als gewone tekst.

::: warning
In de mailbox zien alleen afzender, ontvanger en sysop een persoonlijk bericht. Via de radio gaat het onversleuteld, en niemand controleert de
roepnamen: vertrouwelijke zaken horen er niet in.
:::

## Overige commando’s {#others}

| Commando | Werking |
|---|---|
| `NAME Tom` | naam voor de begroeting |
| `USERS` | stations in de mailbox; `U DL2XYZ` toont het laatste bezoek |
| `MSG DL2XYZ Hallo` | een regel aan een station dat in de mailbox of aan de prompt van de node is |
| `INFO` | tekst van de beheerder |
| `HELP` | lijst van de commando’s; `H READ` legt er een uit |
| `QUIT` | verlaat de mailbox; alles geldt als gezien |
| `BYE` | verlaat haar ook, maar wat nieuw is blijft nieuw |

Na een connect naar de SSID van de mailbox verbreken `QUIT` en `BYE` de verbinding, anders leiden ze terug naar de prompt van de node.

::: since 4.0.4070
| Commando | Werking |
|---|---|
| `USERS *` | alle verbindingen van de node, zoals `USERS` aan zijn prompt |
| `VERSION` | versie van de node |
| `CONVERS 7` | verlaat de mailbox zoals `QUIT` en gaat naar de [convers](page:convers), hier op kanaal 7 |
| `WIDTH 60` | kolommen van je scherm: de lijsten worden daarop ingekort |
| `CHARSET utf8` | tekenset van je scherm, voor de regels van `MSG`; berichten blijven zoals ze geschreven zijn |

Deze woorden gelden alleen voluit geschreven, net als `EXIT` als `QUIT`, `TALK` als `MSG` en `WHO` als `USERS`; een `/` ervoor stoort
niet. `WIDTH` en `CHARSET` gelden voor de [hele node](page:paxnet-visitor#others). Het nummer mag direct achter de letter staan: `R12`,
`L5-9`, `E3`.

De mailbox antwoordt in de vorm van de [prompt](page:paxnet-visitor#prompt). `HELP` en het antwoord op een lege regel tonen welke letters
van een commando volstaan.
:::

## Instellen {#setup}

1. Kies **Extra › PaxNet** en de pagina **Mailbox**.
2. Vink **Mailbox inschakelen** aan.
3. Voer de rubrieken in.
4. Klik op **OK**.

![De pagina «Mailbox» met drie rubrieken](scene:mailbox-settings)

Elke regel is een rubriek, `naam [dagen] [S] beschrijving`:

| Regel | Werking |
|---|---|
| `ALL 90 Alles voor iedereen` | berichten blijven 90 dagen, dat geldt ook zonder opgave |
| `SYSOP 0 S Van de sysop` | ze blijven onbeperkt, en alleen de sysop schrijft er |

De naam bestaat uit hoogstens 8 letters, cijfers, `-` en `_` en mag geen roepnaam zijn. Gebruikers maken geen rubrieken aan.

| Instelling | Betekenis |
|---|---|
| **Eigen SSID** | SSID uit het bereik van PaxNet die direct naar de mailbox leidt; de eerste blijft voor de node. Een station met `LOCAL` onder dezelfde SSID gaat voor |
| **Gelezen bewaren**, **Ongelezen bewaren** | dagen dat persoonlijke berichten blijven, 0 = onbeperkt |
| **Grootte per bericht** | in kB, 1 tot 1000 |
| **Berichten per station en dag** | wat een station in 24 uur mag schrijven, 0 = onbeperkt |
| **Totale grootte** | in MB; is die bereikt, dan neemt de mailbox niets meer aan |

PaxNet verwijdert dagelijks na 4 uur wat verlopen of gewist is. Het aantal berichten staat in de
[PaxNet-status](page:paxnet-operation#status). Een [baken](page:beacon-aprs#variables) met de variabele `%M` noemt de stations die post hebben.

## Sysop {#sysop}

Wie bij de node als [sysop](page:paxnet-sysop) is aangemeld, is dat ook in de mailbox; `SYSOP` werkt daar eveneens. De sysop leest en wist
alles.

| Commando | Werking |
|---|---|
| `D USER` | gebruikers van de mailbox |
| `SETL ALL 3-5 #30` | `SETLIFETIME`: deze berichten blijven 30 dagen, met `#0` onbeperkt |
| `KILL DL1ABC` | verwijdert een station met alle berichten van en aan dat station |

De rubrieken wijzig je aan de prompt van de node met `READ R` en `WRITE R`.

## Problemen oplossen {#trouble}

`*** no such board`
:   Die rubriek bestaat niet. `DIR` toont welke er zijn.

`*** a local mailbox: nothing goes on to`
:   Achter de ontvanger staat `@` met een andere mailbox. Daarheen wordt niets doorgestuurd, en er is niets opgeslagen.

`*** the mailbox is full`
:   **Totale grootte** is bereikt.

De connect naar de SSID van de mailbox leidt naar de prompt
:   De mailbox is uitgeschakeld, of bij **Eigen SSID** staat een andere.
