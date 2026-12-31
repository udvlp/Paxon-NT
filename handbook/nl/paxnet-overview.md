PaxNet is de node in Paxon. Hij verbindt meerdere radiokanalen en IP-trajecten: stations connecten hem, noemen aan de prompt hun doel en
worden daarheen doorverbonden. Met naburige nodes wisselt hij doelen uit via FlexNet en NET/ROM.

Voor gebruik als terminal is PaxNet niet nodig. Het is uitgeschakeld tot je het instelt.

![Gebruikers, buren en de eigen terminal aan PaxNet](drawing:paxnet)

## Functies {#functions}

| Gebied | Functies |
|---|---|
| Gebruikers | prompt met de commando’s van FlexNet, connects over alle kanalen, zoeken naar stations, convers |
| Doorgaand verkeer | connects door de node, een eigen verbinding per deeltraject; UI-frames worden herhaald |
| FlexNet | meting van de looptijd, doelen, zoeken van wegen, headercompressie, buren vinden elkaar zelf |
| NET/ROM | `NODES`, circuits, INP3 |
| Radiokanaal | DAMA-master, meerdere kanalen op één zender |
| Beheer | bakens, blokkering, onderhoud door de sysop via de radio, korte herstart zonder verlies van de verbindingen |

Een IP-router is niet inbegrepen. Een bestaande mailbox kun je [aansluiten](page:paxnet-local).

::: since 4.0.4069
PaxNet heeft ook een [eigen mailbox](page:paxnet-mailbox) voor berichten bij de node, zonder store and forward.
:::

## Kanalen {#channels}

PaxNet werkt op alle apparaten waarbij Paxon laag 2 zelf afhandelt: AXUDP, AXIP, IPKISS, 6PACK, KISS serieel en via TCP, SRP, AATiS-modems,
TNC7multi, PR430, AGWPE en soundmodem. Hostmode-TNC’s en `PC/FlexNet` verzorgen laag 2 in het apparaat en zijn niet geschikt voor links met
buren.

::: since 4.0.4066
Als [toegang](page:paxnet-ports#access) voor gebruikers benut PaxNet ook hostmode-TNC’s en `PC/FlexNet`.
:::

## Beproefde tegenstations {#tested}

| Software | Beproefd |
|---|---|
| (X)NET 1.39 | FlexNet, NET/ROM, INP3, convers, als slave bij de DAMA-master |
| LinBPQ 6.0.26 | NET/ROM, INP3; FlexNet met de FlexNet-uitbreiding |
| FlexNet32 3.3g | FlexNet via AXUDP |
| conversd-saupp 1.70a | convers via TCP |

## Werkwijze {#mode}

De node draait in de core, één per core. Met ingeschakeld PaxNet draait die na het laatste venster door, tot je je op de computer afmeldt.
Voor continu gebruik is de [dienst](page:without-window#system-service) geschikt, ook op een
[computer zonder desktop](page:paxnet-headless).

## Vergunning {#licence}

Een node op de radio is een automatisch werkend station. Afhankelijk van het land is daarvoor een eigen roepnaam of een bijzondere
vergunning nodig, in Duitsland van de Bundesnetzagentur. Zoek dat uit voordat PaxNet op een radiokanaal zendt. Om kennis te maken is een
AXUDP-traject genoeg.

## Pagina’s van dit deel {#pages}

| Taak | Pagina |
|---|---|
| Node in bedrijf nemen | [PaxNet instellen](page:paxnet-setup) |
| Node gebruiken | [Commando’s aan de prompt](page:paxnet-visitor), [Convers](page:convers) |
| Met andere nodes verbinden | [Buren](page:paxnet-neighbours), [Convers-partners](page:convers-partners) |
| Radiokanalen aanpassen | [Kanalen en poortnummers](page:paxnet-ports) |
| Mailbox beheren | [Ingebouwde mailbox](page:paxnet-mailbox) |
| Mailbox aansluiten | [Mailbox bij de node](page:paxnet-local) |
| Onderhoud via de radio | [Sysop](page:paxnet-sysop) |
| Bewaken, blokkeren, bakens zenden | [De node in bedrijf](page:paxnet-operation) |
