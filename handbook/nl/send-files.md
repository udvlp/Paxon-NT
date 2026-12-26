**Bestand › Verzenden** draagt bestanden en teksten over op het gekozen kanaal, met een van de gebruikelijke binaire protocollen of als
gewone tekst.

## Verloop {#steps}

1. Kies het verbonden kanaal en dan **Bestand › Verzenden**.
2. Kies links **Bestand(en)** en rechts het protocol, dan **Volgende**.
3. Stel met **Toevoegen** de bestanden samen. Daaronder staan de grootte en, voor zover bekend, de geschatte duur: naar de laatste
   overdracht op deze verbinding, anders naar de datasnelheid van het radiokanaal (soundmodem, AATiS-modems).
4. Klik op **Voltooien**; verdere stappen zijn optioneel.

![Het verzendvenster met de keuze van het protocol](scene:send)

Meerdere bestanden worden na elkaar overgedragen. De voortgang toont de [statusbalk](page:receive-files#progress), wachtende bestanden
de **Wachtrij** in hetzelfde dialoogvenster. **Annuleren** in de werkbalk breekt de lopende overdracht af.

Je kunt bestanden ook uit de bestandsbeheerder naar het uitvoervenster, een kanaal van de balk of het verzendvenster slepen.

## Protocollen {#protocol}

Beide kanten moeten het protocol kennen:

| Protocol | Kenmerken | Verspreiding |
|---|---|---|
| **Didadit** | checksum per blok, hervatten na afbreken | Paxon en andere nieuwere terminals |
| **YAPP** | checksums (YappC) en hervatten, als de andere kant dat ondersteunt | BPQMail en veel programma’s buiten Duitsland |
| **AutoBin** | checksum aan het eind, geen hervatten | bijna alle Duitse terminals, DieBox, OpenBCM |
| **7Plus** | tekstcodering met foutcorrectie voor berichten, zie [7Plus](page:seven-plus) | mailboxen |
| **GoText** | tekst die bij de ontvanger als bestand wordt opgeslagen | enkele terminals |
| **Tekst** | zonder protocol | elk tegenstation |

## Afbeeldingen verkleinen {#picture}

Bij 1200 bit/s is de doorvoer in het beste geval ruim 100 byte/s; een foto van 3 MB zou meer dan zeven uur duren. **Afbeelding
verkleinen** rekent de gekozen afbeelding vóór het verzenden om. **Langste zijde** en **Kwaliteit** bepalen het resultaat, voorbeeld en
overdrachtsduur lopen mee.

![Een foto wordt vóór het verzenden verkleind](scene:shrink-picture)

Het originele bestand blijft ongewijzigd. **Afbeelding plakken** neemt een afbeelding van het klembord over.

## ZIP en splitsen {#zip}

**Als ZIP verzenden als het dan kleiner is** comprimeert elk bestand waarbij dat loont. Het tegenstation moet het uitpakken.

**Splitsen** in de volgende stap verdeelt grote bestanden, bijvoorbeeld in delen van 10 kB (formaat BinSplit). Na een onderbreking
hoeven dan alleen de ontbrekende delen te worden herhaald. Paxon voegt zulke delen bij ontvangst zelf samen.

## Teksten verzenden {#text}

1. Kies in de eerste stap **Tekstinvoer** in plaats van **Bestand(en)**.
2. Typ de tekst of plak die.
3. Voor een bericht aan een mailbox vul je in de volgende stap onder **Tekst vooraf** het commando in, bijvoorbeeld `s dl2abc Hello`,
   en onder **Tekst achteraf** het eindteken `^Z`.
4. Klik op **Voltooien**.

Beide teksten kun je als **Sjablonen** opslaan. Daarin staat `%n` voor de bestandsnaam, `%p` voor het nummer van het deel en `%q` voor
het aantal delen.

Teksten kun je in de laatste stap [met PGP ondertekenen](page:pgp#sign).

## Problemen oplossen {#trouble}

De overdracht begint niet
:   De andere kant kent het protocol niet of heeft de automatische ontvangst uitgeschakeld.

**Voltooien** is grijs
:   Het kanaal is niet verbonden, of er is geen bestand gekozen.
