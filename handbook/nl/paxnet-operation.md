Deze pagina behandelt bewaking, bakens, blokkeringen en herstarts van de node.

## PaxNet-status {#status}

**Beeld › PaxNet-status** toont de draaiende node, ook die van een andere computer.

![De buren in het venster PaxNet-status](scene:paxnet-status)

| Pagina | Inhoud | Actie |
|---|---|---|
| **Buren** | toestand, looptijd in beide richtingen, kosten, aantal doelen | **Opnieuw opbouwen** zet de link terug |
| **Doelen** | alle bereikbare nodes en stations met kosten en buur | **Zoeken** filtert op roepnaam of alias |
| **Verbindingen** | gebruikers aan de prompt en doorgegeven verbindingen | **Verbreken** beëindigt een verbinding |

Kosten van FlexNet en INP3 zijn looptijden in 1/10 s, kleiner is beter. Bij NET/ROM staat de kwaliteit met `Q`, groter is beter.

::: since 4.0.4069
Is de [mailbox](page:paxnet-mailbox) ingeschakeld, dan noemt de regel boven de pagina’s het aantal berichten, de ongelezen en de grootte.
:::

## Bakens {#beacons}

Bakens van de node staan onder **Verbinding › Baken**: kies als roepnaam die van PaxNet. Ze rusten zolang PaxNet is uitgeschakeld. Tekst,
interval en variabelen beschrijft [Baken en APRS](page:beacon-aprs).

Via de radio bewerkt de sysop ze met `WRITE B`, per regel `minuten poort doel [digipeaters] :tekst`:

```
30 1 QST :PaxNet DB0XYZ, JO40AA
```

`*` in plaats van het poortnummer zendt op alle kanalen van de node. `BEACONS` toont elke gebruiker de lijst.

## Blokkering {#blocked}

De pagina **Blokkering** onder **Extra › PaxNet** bevat per regel `[poort:]patroon [verbindingen]`:

| Regel | Werking |
|---|---|
| `DL1ABC` | geblokkeerd, alle SSID’s, alle poorten |
| `1:DL1ABC` | geblokkeerd op poort 1 |
| `2:DL* 3` | per station hoogstens drie verbindingen op poort 2 |
| `N0CALL*` | alle roepnamen met dit begin |

De roepnaam staat zonder SSID. De eerste passende regel geldt. Ingevoerde buren vallen er niet onder.

## Herstart {#restart}

Bij het afsluiten bewaart PaxNet buren, gebruikers en doorgegeven verbindingen en zet ze na de start voort, als er hoogstens 15 minuten zijn
verstreken. De stations merken alleen een pauze. Dat geldt ook voor updates.

Convers-links via TCP worden opnieuw opgebouwd, de overige alleen als na een update de versie verandert die PaxNet in het convers meldt
(`pax-4.0`, zonder het laatste getal). Alleen zo vernemen de partners de nieuwe. Na een crash of stroomuitval zijn alle verbindingen
verloren.

## Logbestand {#log}

`paxon-core.log` in de gegevensmap bevat toestandswisselingen van de poorten en buren, aanmeldingen en wijzigingen van de sysop. Onder Linux
met systemd staat het ook in het journal.

## Reservekopie {#backup}

De instellingen van PaxNet horen bij de [reservekopie](page:backup). Het sysop-wachtwoord zit er alleen in als wachtwoorden worden
opgenomen.

## Problemen oplossen {#trouble}

De node draait na het afmelden niet door
:   Paxon stopt met de sessie. Voor continu gebruik is de [dienst](page:without-window#system-service) nodig.

**PaxNet-status** ontbreekt in het menu
:   PaxNet is uitgeschakeld.

Een gebruiker houdt het kanaal bezet
:   Verbreek zijn verbinding onder **Verbindingen** en beperk hem in de blokkering.
