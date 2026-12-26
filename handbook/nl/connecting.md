Meerdere verbindingen, paden via digipeaters, de keuze van radiokanaal en SSID en wat er bij het afsluiten gebeurt.

## Kanalen {#channels}

Elke verbinding bezet een *kanaal* van de balk onder het invoervak. `F1` tot `F10` kiezen de kanalen 1 tot 10, met `Shift` 11 tot 20,
met `Ctrl` 21 tot 30.

Een geel blad geeft ongelezen tekst aan. De tekst van een kanaal blijft bewaard nadat de verbinding is verbroken.

Standaard zijn er acht kanalen, 40 zijn mogelijk: **Extra › Instellingen › Algemeen**, veld **Kanalen**. **Regels** bepaalt hoeveel
tekst per kanaal wordt bewaard.

## Station en pad {#path}

In het dialoogvenster **Verbinden** staat onder **Station** eerst het doel, daarachter het digipeaterpad:

| Invoer | Betekenis |
|---|---|
| `DB0XYZ` | rechtstreeks |
| `DB0ABC DB0XYZ` | `DB0ABC` via `DB0XYZ` |
| `DL2ABC-7 DB0XYZ DB0ABC` | via `DB0XYZ`, dan `DB0ABC` |

De digipeaters staan in de volgorde waarin het frame ze passeert. Er zijn er maximaal acht toegestaan; `via` mag ertussen staan.

![Een pad via een digipeater en een weg door het netwerk van digipeaters](drawing:path)

Bij digipeating via het pad wordt van eind tot eind bevestigd: gaat een frame op een deeltraject verloren, dan herhaalt de afzender het
over het hele pad. Digipeaters met netwerkfunctie (FlexNet, NET/ROM, (X)NET, BPQ) bewaken elk deeltraject afzonderlijk. Maak daar
verbinding met de dichtstbijzijnde digipeater en ga verder met `c DB0ABC`.

De lijst van het veld bevat de laatst geroepen stations met hun radiokanaal.

## Radiokanaal {#ports}

Onder **Kanalen** toont het dialoogvenster alle [apparaten](page:devices) die gereed zijn. In deze handleiding heten ze *radiokanalen*,
ter onderscheiding van de kanalen van de balk. Met het toetsenbord kies je ze met `F1` tot `F12`.

![Het dialoogvenster «Verbinden»](scene:connect)

## Eigen roepnaam en SSID {#my-call}

**Eigen roepnaam** bevat alle roepnamen met de SSID's die ervoor zijn vrijgegeven. Verbindingen met hetzelfde tegenstation op hetzelfde
radiokanaal verschillen alleen door de eigen roepnaam; Paxon stelt daarom een vrije SSID voor.

## Verbinding verbreken {#disconnect}

**Verbinding › Verbreken** zendt `DISC` en wacht op de bevestiging (**Verbreken...**). Nog een keer **Verbreken** geeft het kanaal
meteen vrij.

Antwoordt het tegenstation niet meer, dan meldt Paxon na het laatste van de pogingen «Verbindingsfout» en geeft het kanaal vrij. Aantal
en minimale duur staan bij de [AX.25-parameters](page:ax25#page).

## Afsluiten met open verbindingen {#quit}

**Op de achtergrond doorgaan**
:   Het venster wordt gesloten, de verbindingen blijven bestaan. Open je het weer, dan staat ook de intussen ontvangen tekst in de
    uitvoervensters.

**Afsluiten**
:   Het programma stopt en bewaart de toestand van de verbindingen. Bij de volgende start zet het ze voort, als het tegenstation ze nog
    niet heeft opgegeven.

## Opdrachtregel {#keys}

`Esc` opent een opdrachtregel: `c DB0XYZ` maakt een verbinding, `d` verbreekt die. Alle toetsen staan onder
[Toetsen, bestanden, opdrachtregel](page:reference).
