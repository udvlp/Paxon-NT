Een station zonder eigen netwerkprotocol, zoals een mailbox, wordt als lokale buur ingevoerd. PaxNet meldt het in het netwerk en geeft
connects eraan door.

![Connects naar DB0XYZ en naar de mailbox DB0XYZ-8](drawing:paxnet-mailbox)

## Mailbox met eigen roepnaam {#own-call}

De regel op de pagina **Buren** noemt poort, roepnaam en `LOCAL`:

```
1 DB0MBX-8 LOCAL
```

Gebruikers bereiken de mailbox aan de prompt met `C DB0MBX-8`. FlexNet-buren krijgen haar als doel met kosten 20. Gebruikt ze meerdere
SSID’s, dan staat de hoogste erachter: `1 DB0MBX-8 LOCAL 9` omvat 8 en 9.

## Mailbox onder een SSID van de node {#own-ssid}

Een mailbox kan ook een SSID uit het bereik van PaxNet krijgen:

```
1 DB0XYZ-8 LOCAL
```

- Connects naar DB0XYZ-8 gaan uit het hele netwerk naar de mailbox, aan de prompt is `C -8` genoeg.
- Laat ze vier SABM’s onbeantwoord, zwijgt ze 20 seconden lang of weigert ze, dan neemt PaxNet de aanroeper over aan de prompt. Via AXUDP duurt
  dat ongeveer 4 seconden. Drie minuten lang gaan verdere aanroepers daar rechtstreeks heen, tenzij de mailbox weer te horen is.
- De buren krijgen geen extra doel, omdat de SSID al bij de node hoort.
- Minstens één SSID moet PaxNet zelf houden.

## Tekens van FlexNet {#signs}

::: since 4.0.4062
In plaats van `LOCAL` volstaan aan het eind van de regel de tekens van FlexNet; een hoogste SSID staat ervoor: `1 DB0MBX-8 9 $`. PaxNet meet
in geen van deze gevallen een looptijd.

| Regel | Werking |
|---|---|
| `1 DB0MBX-8 $` | als `1 DB0MBX-8 LOCAL` |
| `1 DB0ABC-9 #` | hetzelfde, maar alleen de sysop ziet het station in `LINKS`, `DESTINATIONS` en `FIND` |

Een station met `#`, bijvoorbeeld een serviceterminal, blijft bereikbaar voor iedereen die de roepnaam kent. Aan de buren wordt het gemeld;
met `1 DB0ABC-9 LOCAL )` ook dat niet.
:::

::: since 4.0.4063
Met `@` test PaxNet voortdurend of het station er is: `1 DB0MBX-8 @`. Het stuurt het station elke drie minuten een SABM, na een mislukking elke
minuut. Als antwoord volstaat UA of DM; na UA verbreekt PaxNet meteen met DISC. `LINKS` toont de gemeten looptijd in 1/10 s, bijvoorbeeld
`3/-`; dat zijn ook de kosten van het doel.

- Antwoordt het station niet, dan wacht geen aanroeper meer: onder een SSID van de node krijgt hij meteen de prompt, onder een eigen roepnaam
  van het station een weigering. De buren horen dat het doel ontbreekt.
- Zodra PaxNet het station weer hoort, herhaalt het de test.
- De mailbox mag de roepnaam van de node blokkeren, zolang ze de connect met DM weigert.
:::

## Traject naar de mailbox {#link}

| Mailbox | Traject |
|---|---|
| op een andere computer | AXUDP |
| op dezelfde computer | AXUDP via `127.0.0.1` met twee verschillende UDP-poorten |
| achter een TNC | 6PACK of KISS op een seriële poort |

Schakel op dit traject **Gebruikers mogen verbinden** niet uit als de mailbox zelf connects door PaxNet opbouwt, bijvoorbeeld voor store
and forward. Voor de node is ze een gebruiker.

## Terminal van de beheerder {#terminal}

De eigen roepnamen van Paxon zijn via het kanaal «PaxNet» bereikbaar: een gebruiker geeft aan de prompt `C DL1ABC`, de connect verschijnt in
de terminal. Een vermelding is daarvoor niet nodig.

## Problemen oplossen {#trouble}

In plaats van de mailbox antwoordt de prompt
:   De mailbox heeft de connect niet aangenomen. Controleer het traject met een connect vanuit de terminal en het poortnummer in de regel.

De mailbox kan niet via PaxNet verbinden
:   Bij het kanaal ontbreekt **Gebruikers mogen verbinden**, of **Verbindingen per station** is te laag.
