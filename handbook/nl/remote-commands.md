Verbonden stations besturen Paxon met regels die met `//` beginnen: ze vragen stationsinformatie op, laten een oproepsignaal klinken of
gebruiken vrijgegeven bestanden. Welke commando’s zijn toegestaan, is in het algemeen en per station in te stellen.

## Voorbeelden {#example}

```
//h                 lijst van toegestane commando's
//i                 stationsinformatie
//ri                oproepsignaal op jouw computer
//r report.txt      bestand verzenden
//q                 afscheidstekst en verbinding verbreken
```

Antwoorden beginnen met `<Paxon>:`. Hoofdletters en kleine letters maken niet uit, commando’s kun je afkorten.

Commando’s worden alleen uitgevoerd voor stations van het type **Terminal** en stations van onbekend type. Bij mailboxen en digipeaters
hebben ze geen effect, zodat gelezen berichten geen commando’s uitlokken. Het type ligt vast in de
[stationsdatabase](page:stations#general).

## Overzicht van de commando’s {#commands}

| Commando | Kort | Werking | Standaard |
|---|---|---|---|
| `//help` | `//h` | toont de toegestane commando’s | aan |
| `//info` | `//i` | verzendt de stationsinformatie | aan |
| `//news` | `//ne` | verzendt het nieuws | aan |
| `//name Anna` | `//n` | zet de naam in de stationsdatabase | aan |
| `//echo tekst` | `//e` | zendt de tekst terug | aan |
| `//rtt` | `//rt` | meet de looptijd heen en terug (RTT) | aan |
| `//mheard` | `//mh` | toont de tien laatst gehoorde stations | aan |
| `//time` | `//ti` | toont datum en tijd, ook in UTC | aan |
| `//uptime` | `//up` | toont hoe lang het programma draait | aan |
| `//ring` | `//ri` | laat het oproepsignaal klinken | aan |
| `//version` | `//v` | toont de programmaversie | aan |
| `//comp on` | `//comp` | schakelt de [compressie](page:remote-commands#compression) van de verbinding in, `off` schakelt die uit | aan |
| `//sid` | `//sid` | verzendt de programma-identificatie (SID) | aan |
| `//binmode` | `//bin` | toont of kiest het binaire protocol: `didadit`, `autobin` | aan |
| `//quit` | `//q` | verzendt de afscheidstekst en verbreekt de verbinding | aan |
| `//disconnect` | `//dis` | verbreekt de verbinding zonder afscheidstekst | aan |
| `//sys` | `//sys` | aanmelding als sysop, voorwaarde voor `//delete` | aan |
| `//dir` | `//dir` | toont de inhoud van de vrijgegeven map | uit |
| `//cd map` | `//cd` | gaat naar een andere submap | uit |
| `//read bestand` | `//r` | verzendt een bestand | uit |
| `//delete bestand` | `//del` | verwijdert een bestand, alleen na `//sys` | uit |
| `//cstatus` | `//cs` | toont de bestaande verbindingen | uit |
| `//activity` | `//ac` | toont de tijd sinds de laatste invoer | uit |

::: since 4.0.4074
Heb je de verbinding zelf opgebouwd, dan zet `//echo` een `> ` voor de tekst, tenzij die met `//` begint. Zo kan een bericht dat je in een
niet-herkende mailbox leest, daar geen commando uitlokken.
:::

## Compressie {#compression}

Met `//comp on` vraag ook jij het tegenstation om vanaf dan elk I-frame te comprimeren; Paxon comprimeert de eigen frames dan ook.
`//comp off` beëindigt dat. De methode is die van TNT en LinPac en bespaart bij tekst ongeveer een derde.

## Rechten {#allow}

![De pagina «Afstandsbediening» van de instellingen](scene:remote-commands)

*Algemeen*
:   **Extra › Instellingen › Afstandsbediening**

*Per station*
:   **Extra › Stations**, pagina **Op afstand**, met voorrang boven de algemene instelling. Een vermelding zonder SSID kan commando’s
    voor alle SSID’s blokkeren, maar niet toestaan.

De teksten voor `//info`, `//news` en `//quit` staan onder **Extra › Instellingen › Teksten**.

## Toegang tot bestanden {#files}

1. Leg onder **Extra › Instellingen › Bestanden** bij **Op afstand** de vrijgegeven map vast. Standaard is dat «Paxon» in de map voor
   documenten.
2. Sta `dir`, `cd` en `read` toe, in het algemeen of voor afzonderlijke stations.

De toegang is beperkt tot deze map en de submappen ervan.

## Aanmelden als sysop {#sysop}

`//delete` vereist een aanmelding met `//sys`. Het wachtwoord vul je in bij het station dat zich moet aanmelden:
[Wachtwoorden](page:passwords#add), **Soort** **Sysop**, **Methode** `MD5`. De andere kant heeft hetzelfde wachtwoord nodig.

Op `//sys` zendt Paxon een challenge van tien cijfers. De andere kant antwoordt binnen vijf regels met de MD5-hash van cijfers en
wachtwoord; Paxon berekent die zelf. Na drie mislukte pogingen is de aanmelding voor deze verbinding geblokkeerd.

## Veiligheid {#security}

- AX.25 authenticeert roepnamen niet. Rechten per station beschermen dus niet tegen een vervalste afzenderroepnaam.
- Challenge en antwoord van `//sys` zijn op het kanaal mee te lezen en maken offline-aanvallen mogelijk. Gebruik een lang wachtwoord dat
  alleen hiervoor dient.
- Staan er meer dan 100 frames in de zendwachtrij, dan negeert Paxon verdere commando’s.
