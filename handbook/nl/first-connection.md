Deze pagina toont een volledig verloop: verbinding maken met een digipeater, een commando, de verbinding verbreken. In het voorbeeld
roept `DL1ABC` de digipeater `DB0XYZ`.

## Vereisten {#before}

- een eigen roepnaam onder **Extra › Instellingen › Algemeen**,
- een werkend apparaat onder **Extra › Instellingen › Apparaten**.

Het antennesymbool rechts in de menubalk heeft een groene stip als alle apparaten gereed zijn. Bij een rode stip noemt de tooltip het
betreffende apparaat en de oorzaak.

## Verbinding maken {#connect}

1. Kies in de kanaalbalk een vrij kanaal.
2. Kies **Verbinding › Verbinden** of **Verbinden** in de werkbalk.
3. Vul onder **Station** de roepnaam in: `DB0XYZ`.
4. Kies onder **Eigen roepnaam** roepnaam en SSID.
5. Kies onder **Kanalen** het radiokanaal.
6. Klik op **OK**.

![Het dialoogvenster «Verbinden» met het station DB0XYZ](scene:connect)

Paxon zendt `SABM`, de statusbalk toont **Verbinden...**. Met de `UA` van het tegenstation staat de verbinding:

```
DL1ABC: Verbonden met DB0XYZ
```

::: tip
Digipeaters voor het pad staan achter het doel: `DB0XYZ DB0ABC` roept `DB0XYZ` via `DB0ABC`, zie
[Station en pad](page:connecting#path).
:::

## Commando’s aan het tegenstation {#command}

Invoer gaat met `Enter` vanuit het invoervak onder het uitvoervenster de lucht in. De set commando’s hangt af van de software van het
tegenstation; bij de meeste digipeaters geeft `h` een overzicht en `mh` de laatst gehoorde stations.

![Verbonden met DB0XYZ, het commando mh en het antwoord](scene:main-connected)

Verzonden tekst staat rood in het uitvoervenster, ontvangen tekst blauw. De bijbehorende frames met bevestigingen en herhalingen toont
de [monitor](page:monitor).

## Verbinding verbreken {#disconnect}

**Verbinding › Verbreken** of **Verbreken** in de werkbalk zendt `DISC`. Na de bevestiging meldt het uitvoervenster:

```
DL1ABC: Verbinding met DB0XYZ verbroken
```

De meeste digipeaters verbreken ook op het commando `q`. De tekst blijft in het uitvoervenster staan.

## Problemen oplossen {#trouble}

«Verbindingsfout» na lang **Verbinden...**
:   Op geen enkel `SABM` kwam antwoord; standaard zijn er tien pogingen. Controleer frequentie, offset, datasnelheid, roepnaam met
    SSID en de PTT.

De zender komt op, maar er komt geen antwoord
:   Kijk in de monitor of je het tegenstation wel decodeert. Zo ja, dan ligt het meestal aan het zendsignaal: overmodulatie, te weinig
    zwaai of een te korte TXDELAY.

«Bezet»
:   Het tegenstation heeft het `SABM` met `DM` geweigerd, bijvoorbeeld omdat er geen kanaal vrij is of de SSID niet wordt bediend.

Onder **Kanalen** staat geen radiokanaal
:   Er is geen apparaat gereed. Een klik op het antennesymbool opent de pagina **Apparaten**.

**UI-doel instellen** opent in plaats van **Verbinden**
:   In de kanaalbalk is de monitor gekozen. Ga naar een vrij kanaal.
