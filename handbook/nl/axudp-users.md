De AXUDP-gebruikerstoegang neemt stations van elk adres aan zonder dat ze zijn ingevoerd: voor een digipeater die gebruikers via internet
of HAMNET bereiken. Een link naar één vast tegenstation is daarentegen een apparaat [AXUDP](page:axudp).

## Geschikte tegenstations {#hardware}

Elk programma dat AXUDP met checksum (FCS) zendt en antwoorden op dezelfde UDP-poort ontvangt, bijvoorbeeld:

| Software van het tegenstation | Daar in te voeren |
|---|---|
| Paxon NT | een apparaat [AXUDP](page:axudp) met adres en UDP-poort van de toegang, keepalive ingeschakeld |

De toegang is tot nu toe alleen met Paxon NT beproefd.

## Vereisten {#needs}

- een vast adres of een dynamische DNS-naam,
- in de router port forwarding van de lokale UDP-poort naar de computer, en toestemming in de firewall daarvan.

De gebruikers hebben geen van beide nodig: antwoorden gaan naar het adres en de poort waar hun laatste frame vandaan kwam, en komen zo door
hun router.

## Instellen {#setup}

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `AXUDP-gebruikerstoegang`.
2. De lokale poort blijft 10093, tenzij iets anders is afgesproken.
3. Klik op **OK** en dan op **Toepassen**.
4. Geef de gebruikers het adres, de UDP-poort en de roepnaam van de digipeater.

Per lokale UDP-poort is één gebruikerstoegang mogelijk. AXUDP-apparaten met een vast tegenstation mogen dezelfde poort gebruiken: wat van een
van hun adressen komt, gaat naar hun apparaat, al het andere naar de gebruikerstoegang.

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **Lokale UDP-poort** | ontvangstpoort, die de gebruikers als doelpoort invoeren |
| **Frames tussen deze stations ook rechtstreeks doorgeven** | frames voor een bekende roepnaam gaan ook zonder omweg naar het station daarvan; zonder deze instelling horen de gebruikers alleen de digipeater |

::: since 4.0.4074
Stations kunnen zich daar ook met roepnaam en wachtwoord aanmelden: [Aanmelding bij de AXUDP-gebruikerstoegang](page:paxnet-ports#login).
:::

## Toewijzing van de roepnamen {#calls}

Bij elke roepnaam met SSID onthoudt Paxon adres en poort van het laatste frame. Het gaat om het station dat het heeft gezonden: de laatste
digipeater met gezet H-bit, anders de afzender.

| Frame | Gaat naar |
|---|---|
| voor een bekende roepnaam | het laatste adres daarvan |
| SSID onbekend | alle stations met dezelfde roepnaam en een andere SSID |
| UI-frame voor een onbekende roepnaam, bijvoorbeeld een baken | alle stations met een teken van leven in de laatste 15 minuten |
| ander frame voor een onbekende roepnaam | niemand |

- Elk datagram is een teken van leven, ook een lege keepalive.
- Na 24 uur zonder teken van leven is een station vergeten. De toewijzing blijft na een herstart bestaan.
- Er blijven hoogstens 1000 stations bewaard, 32 per IP-adres; daarna vervallen de stations die het langst stil zijn.
- Tijdens een verbinding verandert een roepnaam pas van adres als het oude 60 seconden stil was.

## Problemen oplossen {#trouble}

**Gereed**, maar geen station bekend
:   Er komt niets binnen: controleer port forwarding, firewall en de gegevens bij de gebruikers.

Een connect naar een gebruiker blijft zonder antwoord
:   Een gebruiker wordt pas bekend door een eigen frame, bijvoorbeeld een connect of een baken. Zonder keepalive sluit zijn router de weg
    al snel weer.

«een ander apparaat is daar al de gebruikerstoegang»
:   Twee gebruikerstoegangen hebben dezelfde lokale UDP-poort.

::: warning
AXUDP kent geen authenticatie. Zonder aanmelding kan bij de gebruikerstoegang iedereen onder elke roepnaam zenden en de frames daarvan ontvangen. Geef daar
geen rechten op grond van de roepnaam alleen.
:::
