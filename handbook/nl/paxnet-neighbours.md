Een buur is een andere node waarmee PaxNet een vaste verbinding onderhoudt en doelen uitwisselt. Beide beheerders voeren de link in.

![Vier nodes met FlexNet en NET/ROM, en wat DB0XYZ daarvan kent](drawing:paxnet-net)

## Buren invoeren {#add}

1. Stel het traject als apparaat in, bijvoorbeeld [AXUDP](page:axudp).
2. Lees onder **Extra › PaxNet**, pagina **Kanalen**, het poortnummer van het kanaal af.
3. Vul op de pagina **Buren** per buur een regel in.
4. Haal op zuivere linktrajecten het vinkje weg bij **Gebruikers mogen verbinden**. De buur en alles wat via hem komt, blijft toegestaan.

![Drie buren: FlexNet, NET/ROM en een mailbox](scene:paxnet-neighbours)

Opbouw van een regel: `poort roepnaam [digipeaters] [soort] [getal] [teken]`

| Regel | Buur |
|---|---|
| `2 DB0ABC` | FlexNet op poort 2 |
| `1 DB0ABC DB0DIG` | FlexNet op poort 1 via de digipeater DB0DIG |
| `3 DB0NET NETROM 192` | NET/ROM met kwaliteit 192 |
| `3 DB0NET INP3` | NET/ROM met INP3 |
| `1 DB0MBX-8 LOCAL` | station zonder netwerkprotocol, zie [Mailbox bij de node](page:paxnet-local) |

## FlexNet {#flexnet}

Kosten zijn looptijden in 1/10 s. PaxNet meet elke link voortdurend en kiest de weg met de kleinste som. Een teken aan het eind van de
regel beperkt wat er wordt gemeld:

| Teken | Werking |
|---|---|
| `-` | buur zelf wordt niet doorgemeld |
| `!` | doelen van de buur worden niet doorgemeld |
| `>` | beide |
| `)` | beide, en gebruikers zien de buur niet |
| `+` | kosten met 2000 verhoogd, alleen uitwijkweg |
| `=` | doelen van de buur worden niet doorgemeld, hijzelf krijgt geen doelen |
| `<` | de buur krijgt geen doelen |

::: since 4.0.4070
Valt een weg uit of wordt hij slechter, dan neemt PaxNet meteen een andere als de kosten daarvan laten zien dat hij niet via PaxNet zelf
terugloopt. Anders trekt het het doel in en wacht het tot de buren dat weten: 30 s en twee looptijden van de langzaamste link, hoogstens 5
minuten zolang de gemelde kosten nog stijgen. Zolang ontbreekt het doel in de lijst.

Een link die in een uur meer dan drie keer uitvalt, kost voor elke volgende uitval 20 meer, tot die uitval een uur geleden is. Moet PaxNet
frames herhalen, dan stijgen de kosten met hun aandeel: gaat elk tweede frame twee keer uit, dan telt de eigen looptijd anderhalf keer,
hoogstens vier keer. Wordt een link plotseling langzamer, dan stijgen zijn kosten na drie metingen.

Komt een verbindingsverzoek via andere nodes bij PaxNet terug of valt de link tijdens de opbouw uit, dan probeert PaxNet het één keer via
een andere weg. Is die er niet, dan krijgt de oproeper meteen een weigering. Antwoordt het opgeroepen station niet of weigert het, dan
blijft het bij één poging.
:::

Met **FlexNet-buren zelf vinden** op de pagina **Kanalen** roepen nodes op een gemeenschappelijk kanaal elkaar met UI-frames aan `FLXNET` en
bouwen ze de link zonder vermelding op. Dat is geschikt voor kanalen waarop alleen bekende nodes werken.

::: since 4.0.4071
Een zo gevonden station geldt pas als node wanneer het op de link de FlexNet-init heeft gezonden. Tot dan heeft het alleen de rechten van een
gebruiker: verbindt het zich met PaxNet en zendt het tekst, of 30 seconden lang niets, dan krijgt het de prompt.
:::

## NET/ROM {#netrom}

1. Geef op de pagina **Netwerk** een **Alias** van hoogstens zes tekens. Zonder alias is NET/ROM uitgeschakeld.
2. Vul de buur in met `NETROM` en de kwaliteit of met `INP3`.
3. Zet voor het kanaal **NET/ROM: NODES zenden en aannemen** aan als daar broadcasts moeten lopen. Met INP3 wisselen de buren hun doelen
   via de link uit.

NET/ROM-buren en de nodes daarachter bereikt PaxNet via circuits, FlexNet-doelen via laag 2.

## Andere kant {#other-side}

In de voorbeelden is PaxNet DB0XYZ onder `paxnet.example.org`; beide kanten gebruiken UDP-poort 10093.

### (X)NET {#xnet}

In `AUTOEXEC.NET`, poort 1:

```
att ip0 axudp 1 1 l10093 d10093 <IP van DB0XYZ>
router flexnet add 1 DB0XYZ
```

Voor NET/ROM en INP3 in plaats van de tweede regel:

```
po 1 acon 1
po 1 quality 200
router bc add 1 DB0XYZ
```

(X)NET antwoordt altijd aan het ingevulde adres en de ingevulde poort. Achter NAT is daarom aan de kant van PaxNet port forwarding nodig.

### LinBPQ {#linbpq}

In `bpq32.cfg` voor NET/ROM:

```
PORT
 PORTNUM=2
 ID=AXUDP
 DRIVER=BPQAXIP
 QUALITY=200
 CONFIG
 UDP 10093
 BROADCAST NODES
 MAP DB0XYZ paxnet.example.org UDP 10093 B
ENDPORT

ROUTES:
DB0XYZ,200,2
***
```

INP3 heeft in de poort `ENABLEINP3=1` nodig, de route `DB0XYZ,200,2,0,0,0,1` en globaal `PREFERINP3ROUTES=1`. LinBPQ verwerpt frames van
stations zonder `MAP`-regel; verbindingen via NET/ROM hebben daar geen last van.

### FlexNet32 {#flexnet32}

1. Voeg in FlexNet een kanaal met het AXIP-stuurprogramma toe. Vul IPv4-adres en UDP-poort van PaxNet en de eigen poort in; standaard is 93.
2. Voer DB0XYZ op dit kanaal als link in.

FlexNet32 controleert afzenderadres en poort. Achter NAT moet de router de poort ongewijzigd laten.

### PaxNet {#paxnet}

Beide kanten voeren het apparaat en de regel voor de buur in. Ontbreekt de regel aan één kant, dan verschijnt de node daar als gewone
gebruiker aan de prompt.

## Zoekwegen voor FIND {#find}

`FIND` roept op alle kanalen waarop gebruikers mogen verbinden. Regels onder **Zoekwegen voor FIND** vervangen deze standaard, bijvoorbeeld
`1` voor poort 1 rechtstreeks en `1 DB0DIG` via een digipeater.

De zoekweg `14 DB0ABC` loopt via een buurnode: die geeft de oproep door en vindt zo stations op zijn gebruikerstoegang. Bij FlexNet hoort de
SSID van de gebruikerspoort erbij, bijvoorbeeld `14 DB0ABC-3`. Elke toegang is een eigen zoekweg; het antwoord noemt
die waaraan het station zit.

::: since 4.0.4064
De node in de zoekweg hoeft geen buur te zijn: PaxNet voegt de tussenliggende nodes zelf in, zoals bij `CONNECT`, ook als de weg via een
andere poort loopt. De ingevulde poort geldt als PaxNet die node daar rechtstreeks hoort of geen weg erheen kent.
:::

PaxNet zelf geeft de zoekoproep van een andere node naar een station dat het niet kent door op alle gebruikerspoorten.

## Instellingen in het netwerk {#settings}

| Instelling | Betekenis |
|---|---|
| **Alias** | naam in NET/ROM, leeg: geen NET/ROM |
| **NODES zenden elke** | interval van de broadcasts in minuten, standaard 60, 0 = nooit |
| **Horizon** | FlexNet-doelen met deze looptijd en meer vervallen, 16 tot 5000, standaard 3000 |
| **Zoekwegen voor FIND** | poorten en digipeaters voor `FIND` |

## Problemen oplossen {#trouble}

De toestand tonen `LINKS` aan de prompt en **Beeld › PaxNet-status**, de frames de [monitor](page:monitor).

Toestand **opbouw**
:   De buur antwoordt niet. Controleer traject, poortnummer en roepnaam met SSID.

Toestand **wacht**
:   Laag 2 staat, het netwerkprotocol meldt zich niet: aan de andere kant ontbreekt de regel, of die is voor het andere protocol ingesteld.

Toestand **verbonden**, maar geen doelen
:   Na de opbouw kan de eerste uitwisseling bij FlexNet enkele minuten duren. Blijft de lijst leeg, dan houdt een teken in de regel van de
    andere kant de doelen tegen.

Kosten 600 kort na de opbouw
:   De looptijd is nog niet gemeten. De waarde daalt met de volgende metingen. Na een uitval van de link toont FlexNet zijn gebruikers
    langer hogere kosten, omdat zijn gemiddelde met 600 begint; PaxNet rekent dat vanaf versie 4.0.4070 eruit.

«Regel niet begrepen»
:   De volgorde van de gegevens klopt niet, of het poortnummer ontbreekt.
