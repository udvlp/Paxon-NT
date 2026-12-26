Een partner is de convers-server van een andere node. Via de link wisselen beide servers deelnemers, onderwerpen en teksten van alle kanalen
uit.

![Drie verbonden servers en een tweede weg, die een lus zou geven](drawing:convers)

## Partners invoeren {#add}

Stem de link af met de beheerder van de andere kant en vul hem in onder **Extra › PaxNet** op de pagina **Convers**, per partner een regel:

![Twee partners, een via AX.25 en een via TCP](scene:convers-partners)

| Regel | Link |
|---|---|
| `DB0ABC` | via AX.25, PaxNet kiest de weg zoals bij een connect |
| `2:DB0NET DB0DIG` | op poort 2 via de digipeater DB0DIG |
| `convers.example.org:3600` | via TCP; zonder poort 3600 |

De sysop voert partners ook in de convers in: `/links + 2:DB0ABC` en `/links - DB0ABC`.

## Roepnaam van de link {#call}

Tussen directe buren bestaat al de verbinding voor FlexNet of NET/ROM. Voor de convers is een tweede paar roepnamen nodig: PaxNet gebruikt
de hoogste vrije SSID van zijn bereik. **SSID van** en **tot** moeten daarom minstens twee SSID's omvatten. De andere kant ziet de connect
van deze roepnaam.

## Andere kant {#other-side}

| Software | Vermelding |
|---|---|
| PaxNet | DB0XYZ als partner; beide kanten roepen, de tweede link vervalt |
| (X)NET | DB0XYZ als link in de convers-server; beproefd via AX.25 in beide richtingen |
| conversd | server `db0xyz` als toegestane link; beproefd via TCP |

Via TCP bouwt altijd PaxNet de verbinding op en neemt er zelf geen aan. Twee nodes met PaxNet verbinden daarom via AX.25, bijvoorbeeld op
een AXUDP-traject. De naam van de server is de roepnaam in kleine letters.

## Opbouw van het netwerk {#topology}

Tussen twee servers mag er maar één weg zijn. Herkent PaxNet een lus, dan verbreekt het de link en probeert het die pas na 30 minuten
opnieuw. Een reserveweg kun je daarom niet ernaast invoeren; wijzig bij uitval de regel.

## Gedrag {#behaviour}

- PaxNet roept een partner 15 seconden na de start, bij AX.25 een van beide kanten pas na 75 seconden, zodat de connects elkaar niet
  kruisen.
- Na een mislukte poging volgt de volgende na 75 seconden; de tussentijd verdubbelt tot een uur.
- Partners zijn onafhankelijk van **Gebruikers mogen verbinden** toegestaan.
- Links via TCP worden na een herstart opnieuw opgebouwd.

## Problemen oplossen {#trouble}

`/links` toont de toestand van de links, aan de sysop ook de partners zonder link.

De link komt niet tot stand
:   Test de weg met een connect van de prompt naar de partner. Via TCP weigert de andere kant mogelijk een onbekende server.

De partner verschijnt als gebruiker aan de prompt
:   Aan één kant ontbreekt de vermelding.

Met een directe buur komt er geen link
:   PaxNet heeft maar één SSID, of alle andere zijn met `LOCAL` bezet.

De link wordt na korte tijd verbroken, dan 30 minuten pauze
:   Er is een tweede weg naar dezelfde server. `/hosts db0abc` toont hem.
