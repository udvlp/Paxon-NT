Een TNC of geluidskaart kan maar door één programma tegelijk worden geopend. Paxon stelt zijn radiokanalen daarom via een KISS- en een
AGWPE-server aan andere programma’s beschikbaar, bijvoorbeeld voor een APRS-kaart.

::: since 4.0.4071
Scripts en AI-agenten hebben een eigen interface, zie [Scripts en AI-agenten](page:scripts).
:::

## Inschakelen {#switch-on}

1. Klik rechts in de menubalk op de naam van de computer en kies **Bereikbaar vanaf andere computers**.
2. Zet op de pagina **KISS-server** de optie **KISS-server inschakelen** aan.
3. Klik op **Toepassen**. Daaronder staat het adres van de server.
4. Kies in het andere programma *KISS via TCP* (ook *TCPKISS* of *Network KISS*) met het adres `127.0.0.1` en poort `8001`.

![De pagina «KISS-server» met een verbonden programma](scene:kiss-server)

De pagina toont de verbonden programma’s. De frames die ze verzenden, verschijnen in de [monitor](page:monitor).

## KISS of AGWPE {#which}

| Pagina | Gebruik |
|---|---|
| **KISS-server** | programma’s die een KISS-TNC via TCP aanspreken; laag 2 zit in het programma |
| **AGWPE-server** | programma’s voor de AGW Packet Engine; bovendien verbindingen via laag 2 van Paxon en monitorgegevens |

Beide servers kunnen tegelijk draaien. Gebruikelijk zijn poort 8001 voor KISS en 8000 voor AGWPE. Voor APRS zijn beide geschikt.

::: since 4.0.4065
Zendt een programma via KISS met ACKMODE, dan bevestigt Paxon elk frame zodra het is uitgezonden.
:::

## Verbindingen {#connections}

Via de AGWPE-server kan een programma verbindingen opbouwen en onder zijn aangemelde roepnaam aannemen. Geef het daarvoor een SSID die
Paxon niet gebruikt: verbindingen naar eigen roepnamen van Paxon gaan altijd naar Paxon. Melden twee programma’s dezelfde roepnaam aan, dan
krijgt het eerste die.

Deze verbindingen bezetten geen kanaal in Paxon. De pagina **AGWPE-server** toont ze bij het betreffende programma. Stopt het programma,
dan verbreekt Paxon de verbindingen ervan.

Programma’s met een eigen laag 2 kunnen ook via KISS verbindingen onderhouden, maar niet via hostmode-TNC’s en FlexNet.

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **Alleen programma’s op deze computer** | alleen lokaal toegang |
| **Ook programma’s in het lokale netwerk** | toegang vanaf andere computers via het adres van deze computer |
| **Alleen deze adressen** | beperking tot adressen of netwerken, gescheiden door komma’s, bijvoorbeeld `192.168.1.0/24`; leeg: alle |
| **Kanaal** | één radiokanaal of **Alle kanalen**; dan kiest het programma met het poortnummer, de toewijzing toont de lijst eronder |
| **Programma’s krijgen ook wat Paxon en andere programma’s zenden** | zonder vinkje krijgen ze alleen ontvangen frames |

::: warning
KISS en AGWPE kennen geen werkzame authenticatie. Wie de poort bereikt, kan met jouw transceivers zenden. Open hem alleen in vertrouwde
netwerken, zo mogelijk alleen voor afzonderlijke adressen, en stuur hem niet vanaf internet door.
:::

## Problemen oplossen {#trouble}

«Draait nog niet»
:   De poort is bezet, vaak door Dire Wolf op 8001. Kies een andere, ook in het programma.

«Een apparaat van Paxon maakt al verbinding met poort 8001 van deze computer»
:   Dire Wolf is als [apparaat](page:devices) ingesteld en luistert zelf op deze poort. Kies voor de server een andere, bijvoorbeeld 8002.

Het programma ontvangt niets
:   Controleer of de pagina het als verbonden toont en vergelijk het poortnummer. Sommige programma’s tellen vanaf 0, andere vanaf 1.

Het programma zendt niet
:   Het radiokanaal moet in Paxon gereed zijn. Verschijnt het frame in de monitor, dan heeft Paxon het verzonden.

Het programma bouwt geen verbinding op
:   Verbindingen via laag 2 van Paxon vereisen de **AGWPE-server**. Controleer het poortnummer en kijk in de monitor of `SABM` wordt
    verzonden en beantwoord.

Het programma is niet bereikbaar
:   Het moet zijn roepnaam aanmelden, en die mag niet in Paxon zijn ingevuld.

Via hostmode-TNC of FlexNet ontvangt het programma alleen
:   Deze apparaten accepteren alleen UI-frames met tekst, zoals bij APRS, en verbindingen via de **AGWPE-server**.

Een radiokanaal ontbreekt in de lijst
:   Radiokanalen van hostmode-TNC’s en FlexNet verschijnen alleen als het apparaat draait.
