Paxon houdt een lijst van alle gehoorde stations bij en reconstrueert uit de frames op het kanaal de tekst van verbindingen van anderen.

## Gehoorde stations {#heard}

`F12` toont de lijst onder de monitor, het laatst gehoorde station eerst:

![De lijst van gehoorde stations](scene:heard)

| Kolom | Betekenis |
|---|---|
| **Laatst gehoord** | tijd, bij oudere vermeldingen met datum |
| **Kanaal** | radiokanaal |
| **Pad** | **direct** of de gepasseerde digipeaters |
| **Frames** | aantal ontvangen frames |
| **Signaal** | niveau en kwaliteit van het laatste frame, bij de soundmodem en bij AXUDP versie 2 (daar van de ontvanger aan de andere kant) |

Een dubbelklik opent **Verbinden** met roepnaam, omgekeerd digipeaterpad en radiokanaal. De verbinding bezet het eerstvolgende vrije
kanaal.

**direct** zegt alleen dat je het station zonder digipeater ontvangt; de omgekeerde weg kan slechter zijn.

## Verbindingen volgen {#follow}

**Beeld › Verbinding volgen** zet de tekst van beide richtingen in de juiste volgorde bij elkaar en verwijdert herhalingen:

![DL2ABC-7 leest in de mailbox DB0ABC](scene:follow)

Het venster toont eerst de nieuwste verbinding, inclusief de al ontvangen frames; andere kies je onder **Verbinding**. Niet ontvangen
frames zijn gemarkeerd met «hier ontbreken frames».

Vanuit de monitor opent **Verbinding volgen** in het contextmenu van een frame het venster voor de verbinding ervan.

::: tip
AX.25 is onversleuteld. Ook jouw verbindingen kan elk station binnen bereik zo volgen.
:::

## Ping {#ping}

::: since 4.0.4065
De ping stuurt vijf TEST-frames na elkaar naar een station, zonder verbinding. Het andere station stuurt elk frame terug (AX.25 2.2):

1. Kies **Extra › Ping**, of **Ping** in het contextmenu van een station in de lijst van gehoorde stations.
2. Controleer **Station en pad** (digipeaters na de roepnaam), **Eigen roepnaam** en **Kanaal**.
3. Klik op **Starten**.

![Ping naar DB0ABC: één frame bleef onbeantwoord](scene:ping)

**Heen en terug** telt vanaf het overdragen van het frame aan het apparaat tot het antwoord, dus met het wachten op een vrij kanaal en beide
uitzendingen. Komt er na het uitzenden 10 seconden lang niets, per digipeater 10 seconden langer, dan geldt het frame als onbeantwoord en
volgt het volgende.

Stations van vóór AX.25 2.2 kennen `TEST` vaak niet en zwijgen. Geen antwoord betekent dus niet dat het traject gestoord is. Hostmode-TNC’s
en PC/FlexNet zijn niet te kiezen: daar maakt het apparaat de frames.
:::
