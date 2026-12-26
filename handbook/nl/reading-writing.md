Functies van uitvoervenster en invoervak, opname, tekstblokken en tekensets.

## Verzenden {#input}

`Enter` verzendt de regel waarin de cursor staat. Verzonden regels blijven in het invoervak staan en kun je opnieuw verzenden.

- `Ctrl` en `Enter`: nieuwe regel zonder te verzenden.
- `Ctrl`, `Shift` en `Enter`: regel zonder afsluitende CR verzenden.
- `^` en een letter: stuurteken, bijvoorbeeld `^Z` (0x1A) als einde van een bericht in veel mailboxen.

Regels die je vanaf het klembord plakt, worden pas met `Enter` verzonden.

## Terugbladeren {#scroll}

Met muiswiel, schuifbalk en `Page Up` blader je in het uitvoervenster. Nieuwe tekst verschuift het beeld daarbij niet. `F11` springt
naar het einde en naar het invoervak; `Tab` en `Shift` en `Tab` wisselen tussen de vakken.

![Uitvoervenster, invoervak en monitor](scene:main-connected)

## Zoeken en kopiëren {#find}

**Bewerken › Zoeken** (`Ctrl` en `F`) doorzoekt het actieve vak, `Ctrl` en `G` springt naar de volgende vindplaats. Geselecteerde tekst
kopieer je met `Ctrl` en `C`. **Bewerken › Uitvoervenster wissen** maakt het uitvoervenster van het kanaal na bevestiging leeg.

## Opname in een bestand {#save}

**Bestand › Opslaan** schrijft vanaf dat moment alle tekst van het kanaal in een bestand, tot je nogmaals **Opslaan** kiest. De statusbalk
toont de bestandsnaam. Een bestaand bestand kan worden aangevuld.

Is er tekst geselecteerd, dan slaat het commando alleen de selectie op.

## Tekstblokken {#macros}

Tien teksten kun je aan toetsen toewijzen, onder **Extra › Instellingen › Teksten** vanaf «Tekstblok 1 (Ctrl+1)».

1. `Ctrl` en `1` tot `9` verzendt het blok meteen.
2. `Ctrl`, `Shift` en `1` tot `0` voegt het in het invoervak in.

Het tiende blok is alleen op de tweede manier bereikbaar, omdat `Ctrl` en `0` de lettergrootte terugzet.

## Lokale echo {#echo}

Paxon toont verzonden tekst zelf. Zendt het tegenstation een echo, schakel dan **Verbinding › Lokale echo** voor dit kanaal uit.

## Tijdstempel {#timestamp}

**Tijdstempel** onder **Extra › Instellingen › Algemeen** zet de ontvangsttijd voor de tekst. Los daarvan toont de tooltip aan de
linkerrand van de regel die tijd.

## Tekenset {#charset}

Bij ontvangst herkent Paxon de codering zelf. Voor het verzenden geldt **Verbinding › Tekenset**, per verbinding:

| Keuze | Gebruik |
|---|---|
| **Latin-1** | standaard; oudere mailboxen en terminals (Windows-1252) |
| **UTF-8** | actuele software |
| **Automatisch** | UTF-8, zodra het tegenstation dat gebruikt |

## Lettergrootte {#zoom}

`Ctrl` en `+` of `-` wijzigt de lettergrootte in uitvoervenster, invoervak en monitor, `Ctrl` en `0` zet die terug. Lettertype en kleuren
staan onder [Weergave en geluiden](page:look-sound).
