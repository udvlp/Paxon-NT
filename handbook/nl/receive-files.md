Paxon herkent het begin van een overdracht aan de protocolkop en slaat het bestand op in de ontvangstmap.

## Voortgang {#progress}

De statusbalk toont voortgangsbalk, bestandsnaam en grootte:

![Er komt een bestand binnen: 42 procent](scene:transfer#marks)

De balk (1) hoort bij het gekozen kanaal; overdrachten op andere kanalen lopen onafhankelijk daarvan door. Aan het eind speelt Paxon
een geluid af en noemt het in het uitvoervenster de plaats van het bestand. **Annuleren** in de werkbalk breekt de ontvangst af.

## Ontvangstmap {#folder}

De map staat onder **Extra › Instellingen › Bestanden** bij **Ontvangst**; standaard is het de map voor downloads. Bestaande bestanden
worden niet overschreven; een bestand met dezelfde naam heet bijvoorbeeld `Antenna (1).jpg`.

## Automatische ontvangst {#automatic}

Herkend worden Didadit, YAPP, AutoBin, 7Plus en GoText. Op dezelfde pagina leg je vast wanneer de ontvangst start:

| Instelling | Betekenis |
|---|---|
| **altijd** | bij elk station |
| **niet bij box/digi** | alleen bij terminals, niet bij mailboxen en digipeaters |
| **nooit** | de ontvangst start niet |

Bepalend is het stationstype dat Paxon herkent of dat je in de [stationsdatabase](page:stations#general) vastlegt.

## Hervatten na een onderbreking {#resume}

Onvolledige bestanden van Didadit en YAPP blijven 30 dagen bewaard. Wordt hetzelfde bestand opnieuw verzonden, dan gaat de overdracht
verder waar die werd afgebroken; bij YAPP moet de andere kant dat ondersteunen. AutoBin begint altijd van voren af aan.

## Gesplitste bestanden {#parts}

Paxon voegt gesplitste bestanden samen zodra alle delen er zijn. Voor 7Plus geldt hetzelfde, inclusief de
[foutcorrectie](page:seven-plus#damaged).

## Problemen oplossen {#trouble}

In het uitvoervenster verschijnen binaire gegevens
:   De ontvangst is niet gestart. Controleer **Automatische ontvangst** en het stationstype, en laat het bestand opnieuw verzenden.

De overdracht hapert
:   Controleer het traject in de [monitor](page:monitor) of in de [linkinspector](page:ax25#inspector). Veel `REJ` en herhaalde
    I-frames wijzen op overdrachtsfouten of collisions.

::: warning
De checksums bewaken de overdracht, niet de inhoud. Open programma's en documenten alleen als ze uit betrouwbare bron komen.
:::
