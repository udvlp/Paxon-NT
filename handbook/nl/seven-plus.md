7Plus codeert binaire bestanden als tekst, zodat ze als berichten in mailboxen kunnen worden opgeslagen en doorgestuurd. Paxon bevat
codering, decodering en foutcorrectie; een extern programma is niet nodig.

## Ontvangen {#receive}

Lees de berichten met de delen in willekeurige volgorde, het best via de [markeringen in de lijst](page:mailbox#mark). Delen hebben de
extensies `.p01`, `.p02` enzovoort, een ongesplitst bestand `.7pl`.

Paxon slaat de delen op in de ontvangstmap en meldt welke er nog ontbreken. Met het laatste deel decodeert het het bestand, meldt
«7Plus-bestand gedecodeerd» en verwijdert de delen.

Beide zijn uit te schakelen onder **Extra › Instellingen › Bestanden**: **Delen automatisch samenvoegen** en **Delen daarna
verwijderen** (`decode_7plus` en `delete_7plus_parts` onder `[files]` in `paxon.toml`).

## Foutcorrectie {#damaged}

Elke regel heeft een checksum. Losse tekenfouten corrigeert Paxon zelf. Ontbreken er regels of zijn ze niet te corrigeren, dan schrijft
het een *foutrapport* (`.err`):

1. Stuur het foutrapport als bericht naar de afzender van het bestand.
2. Die maakt daaruit een *correctiebestand* (`.cor`) met de ontbrekende regels.
3. Lees het correctiebestand. Paxon vult de regels aan en decodeert het bestand.

De delen moeten tot dan in de ontvangstmap blijven staan. Foutrapport en correctiebestand komen overeen met die van 7PLUS 2.25.

## Verzenden {#send}

1. Kies op het kanaal van de mailbox **Bestand › Verzenden** en het protocol **7Plus**.
2. Kies het bestand, hooguit 8 MB.
3. Vul in de volgende stap onder **Tekst vooraf** het verzendcommando in, bijvoorbeeld `s pictures@dl %n (%p/%q)`, en onder
   **Tekst achteraf** het eindteken `^Z`. Zo wordt elk deel een eigen bericht. Beide staan ook onder **Sjablonen**.
4. Klik op **Voltooien**.

De syntaxis van het verzendcommando hangt af van de mailboxsoftware.

## Correctiebestand maken {#correction}

Ontvang je een foutrapport over een bestand dat je zelf hebt verzonden, dan maakt Paxon het correctiebestand en biedt het aan om dat te
verzenden. Voorwaarde is dat het originele bestand ongewijzigd op dezelfde plaats staat.

::: tip
Bij een rechtstreekse verbinding tussen twee terminals is Didadit de betere keuze: het draagt binair over, dus met minder overhead, en
kan overdrachten hervatten.
:::
