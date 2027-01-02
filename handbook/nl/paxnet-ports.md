De pagina **Kanalen** onder **Extra › PaxNet** legt vast waar de node werkt en wat op elk kanaal is toegestaan.

![De kanalen van PaxNet met poortnummers en eigenschappen](scene:paxnet-channels)

## Poortnummers {#numbers}

Gebruikers, sysop en de regels van de instellingen duiden een kanaal aan met zijn nummer, 0 tot 99. Standaard is dat de plaats in de lijst
met apparaten, geteld vanaf 0. Wijzig je een **Poortnummer** in het dialoogvenster, dan past Paxon de regels van buren, zoekwegen en
blokkering aan.

Gebruikelijk zijn lage nummers voor gebruikerskanalen. Ze staan in `PARMS` en horen in de tekst voor `INFO`. Hetzelfde nummer toont de
[monitor](page:monitor#line).

::: since 4.0.4067
Een getal achter de node in het pad van een UI-frame duidt eveneens het kanaal aan: met het pad `DB0XYZ 2` gaat het op poort 2 naar buiten.
PaxNet haalt het getal uit het pad.
:::

## Eigenschappen {#properties}

Het selectievakje in de lijst schakelt PaxNet op het kanaal in. Voor het geselecteerde kanaal geldt:

| Instelling | Werking |
|---|---|
| **Gebruikers mogen verbinden** | uit: alleen buren en wat via hen komt; voor linktrajecten |
| **Alleen voor PaxNet, niet voor Paxon** | de terminal neemt daar geen connects aan en biedt het kanaal bij het verbinden niet aan |
| **FlexNet-buren zelf vinden** | zie [FlexNet](page:paxnet-neighbours#flexnet) |
| **NET/ROM: NODES zenden en aannemen** | zie [NET/ROM](page:paxnet-neighbours#netrom) |
| **DAMA-master** | PaxNet pollt de gebruikers van het kanaal |

Zonder **Alleen voor PaxNet, niet voor Paxon** delen terminal en node het kanaal; de roepnamen bepalen wie een connect krijgt.

## Hostmode-TNC’s en PC/FlexNet {#access}

::: since 4.0.4066
Op de kanalen van deze apparaten biedt PaxNet alleen toegang: stations connecten daar met de node en vanaf de prompt zijn stations op het
kanaal bereikbaar. De kanalen staan in de lijst zodra het apparaat loopt, zijn uitgeschakeld en hebben de eigenschap **alleen toegang**.

| | Op deze kanalen |
|---|---|
| mogelijk | connects met de prompt, met bestemmingen en buren op andere kanalen, met stations op het kanaal, gehoorde stations, bakens |
| niet mogelijk | buren, digipeating, `FIND`, `PING`, DAMA-master |

- Elke roepnaam van PaxNet bezet een kanaal van de hostmode-TNC, na die van Paxon. Stel niet meer SSID’s in dan de TNC vrije kanalen heeft.
- Naar buiten roept PaxNet met de roepnaam van de gebruiker en de omgekeerde SSID: `DL1ABC-1` wordt `DL1ABC-14`.
- Verbindingen via deze kanalen eindigen als de core herstart.
- `PC/FlexNet` en PaxNet hebben verschillende roepnamen nodig.
- Ondersteunt de TNC [6PACK](page:sixpack) of [KISS](page:kiss), stel hem dan liever zo in: dan gelden deze beperkingen niet.

De functie is nog niet met een TNC of `PC/FlexNet` beproefd.
:::

## Toegang via internet {#internet}

Gebruikers vanaf elk adres bereiken PaxNet via het apparaat [AXUDP-gebruikerstoegang](page:axudp-users) zonder daar te zijn ingevoerd.
Roepnamen worden op dit kanaal niet gecontroleerd. Gebruik het daarom niet voor links: buren krijgen een eigen apparaat [AXUDP](page:axudp).

## Aanmelding bij de AXUDP-gebruikerstoegang {#login}

::: since 4.0.4074
In de eigenschappen van het apparaat [AXUDP-gebruikerstoegang](page:axudp-users) kun je op de pagina **Aanmelding** instellen dat stations
zich eerst bij [PaxNet](page:paxnet-overview) aanmelden. Tot dan neemt de toegang van een station alleen connects naar PaxNet zelf aan, en
daar heeft het alleen de prompt: geen verdere connects, geen digipeating, geen convers, geen mailbox.

1. Neem de poort bij PaxNet in gebruik, zie [Eigenschappen](page:paxnet-ports#properties).
2. Schakel **Stations melden zich bij PaxNet aan met LOGIN** in.
3. Voer onder **Toegelaten** per regel een roepnaam zonder SSID in en daarachter het wachtwoord, minstens 20 tekens. Het geldt voor alle SSID’s.
4. Geef elke gebruiker zijn wachtwoord langs een vertrouwelijke weg, niet via de ether en niet via de toegang.

De gebruiker verbindt zich met PaxNet, voert [`LOGIN`](page:paxnet-visitor#others) in en beantwoordt de vraag naar vijf posities van het
wachtwoord.

- De aanmelding geldt voor alle SSID’s van de roepnaam op dit adres, ook na de disconnect en voor verdere connects. Ze eindigt bij een ander adres,
  na een uur zonder teken van leven en als je de roepnaam verwijdert. Met keepalive blijft ze behouden.
- Na drie foute antwoorden is de roepnaam 60 minuten geblokkeerd.
- Aan niet aangemelde stations zendt de toegang alleen wat voor hen bestemd is, geen bakens.
- Ook de sysop meldt zich hier eerst met `LOGIN` aan, daarna met `SYSOP`.
- Buurnodes kunnen zich niet aanmelden. Ze hebben een apparaat [AXUDP](page:axudp) met een vast adres nodig.

AXUDP blijft onversleuteld: elke aanmelding geeft vijf tekens van het wachtwoord prijs, en wie het adres van een aangemelde gebruiker vervalst,
kan onder diens naam zenden. Gebruik lange, willekeurige wachtwoorden en wijzig ze af en toe.
:::

## DAMA {#dama}

Als DAMA-master pollt PaxNet de verbonden stations om de beurt, ze zenden alleen op verzoek. Dat voorkomt collisions op kanalen waarop de
gebruikers elkaar niet horen.

- Stations met gegevens worden vaker gepolld, inactieve maar om de 10 seconden.
- Om de 30 seconden laat de master een pauze voor nieuwe connects.
- Op een kanaal mag maar één master werken. Op linktrajecten blijft DAMA uit.

De gebruiker hoeft DAMA in Paxon niet in te schakelen; zijn terminal herkent de master aan diens frames.

::: more
De functie is met (X)NET als slave beproefd, nog niet met een TNC op een radiokanaal.
:::

## Meerdere kanalen op één zender {#shared}

Delen kanalen een zender of een antenne, dan mogen ze niet tegelijk zenden. Onder **Kanalen op één zender, per regel** staat per zender een
regel met de poortnummers en de baudrate op de radio:

```
1 2 9600
```

De kanalen zenden dan om beurten. Paxon berekent de zendtijd uit lengte en baudrate; zonder opgave geldt 1200 bit/s. Soundmodems aan
dezelfde transceiver stemmen onderling al zelf af.

## Zendparameters {#tx}

TX-delay, persistence en slottime horen bij het apparaat en staan onder **Extra › Instellingen › Apparaten**. De sysop kan de TX-delay ook
[via de radio](page:paxnet-sysop#commands) wijzigen.
