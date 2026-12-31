Lettertype, kleuren, geluiden en meldingen gelden voor het venster en staan los van apparaten en verbindingen.

## Lettertype en kleuren {#display}

**Extra › Instellingen › Weergave**:

![De pagina «Weergave» van de instellingen](scene:display)

**Lettergrootte**
:   75 tot 300 procent voor uitvoervenster, invoervak en monitor, ook met `Ctrl` en `+` of `-`.

**Moderne letter**
:   Schaalbare letter; zonder vinkje de bitmapletter van Paxon 3.

**Uiterlijk**
:   **Licht**, **Donker** of **Zoals het systeem**.

De kleuren zijn voor **Uitvoer**, **Invoer** en **Monitor** afzonderlijk instelbaar, **Voorbeeld** toont het resultaat.
**Standaardkleuren** herstelt de standaard.

## Werkbalk {#toolbar}

**Beeld › Werkbalk** bepaalt het opschrift: **Tekst rechts**, **Tekst onder** of **Alleen pictogrammen**.

## Geluiden {#sounds}

**Extra › Instellingen › Geluiden**:

![De pagina «Geluiden» van de instellingen](scene:sounds)

1. Kies onder **Gebeurtenis** de aanleiding, bijvoorbeeld «Verbinding: tot stand gebracht (inkomend)».
2. Kies het **Geluid**: **geen**, **PC-luidspreker** of **Wave-bestand**.

De toewijzing van alle geluiden vormt een **Schema**, dat je met **Opslaan** en **Laden** kunt bewaren en uitwisselen. Afwijkende
geluiden per station staan in de [stationsdatabase](page:stations#own).

## Meldingen {#notifications}

**Als Paxon niet vooraan is** op dezelfde pagina schakelt per gebeurtenis een melding van het besturingssysteem in: verbindingen,
verbroken verbindingen, verbindingsfouten, `//ring`, ontvangen tekst en bestandsoverdrachten. Standaard staat ze aan bij inkomende
verbindingen en bij `//ring`. Een klik op de melding toont het kanaal.

Op Linux is de meldingsfunctie van de desktop nodig; macOS vraagt één keer of Paxon meldingen mag tonen.

Er verschijnt geen melding
:   Controleer in de systeeminstellingen de toestemming voor Paxon en de modus «Niet storen».

## Schermlezers {#screen-reader}

::: since 4.0.4070
Het venster en alle dialogen zijn met een schermlezer te lezen en te bedienen: op Linux via AT-SPI, op macOS met VoiceOver, op Windows
via UI Automation, bijvoorbeeld met NVDA of Verteller. Zolang Paxon vooraan is, wordt nieuwe tekst van het getoonde kanaal voorgelezen,
de monitor niet. In Paxon hoeft niets te worden ingeschakeld. In de browser werkt dit niet.
:::
