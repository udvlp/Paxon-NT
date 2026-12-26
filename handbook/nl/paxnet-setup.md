Deze pagina stelt een node met één gebruikerskanaal in. Buren en verdere functies volgen op de volgende pagina's.

## Vereisten {#needs}

- Minstens één [geschikt apparaat](page:paxnet-overview#channels), ingesteld en bedrijfsklaar.
- Een roepnaam voor de node. Roepnamen met SSID die onder **Extra › Instellingen** als eigen roepnaam staan, blijven van de terminal; PaxNet
  neemt ze niet aan.

## Inschakelen {#switch-on}

1. Kies **Extra › PaxNet**.
2. Vul onder **Roepnaam (zonder SSID)** de roepnaam in, bijvoorbeeld `DB0XYZ`.
3. Leg met **SSID van** en **tot** het bereik vast waarop de node luistert. Met de eerste SSID meldt hij zich.
4. Kruis **PaxNet inschakelen** aan.
5. Controleer onder **Kanalen** op welke kanalen PaxNet werkt en of daar **Gebruikers mogen verbinden** aanstaat.
6. Klik op **OK**.

![PaxNet met roepnaam, SSID-bereik en sysop-wachtwoord](scene:paxnet)

Het dialoogvenster toont de status «Gereed - DB0XYZ» zodra de node draait.

::: tip
Kies het SSID-bereik ruim. De [convers](page:convers-partners#call) gebruikt voor directe buren een tweede SSID, een
[mailbox](page:paxnet-local) kan er nog een krijgen. FlexNet meldt het hele bereik als één doel.
:::

## Testen {#test}

PaxNet verschijnt in het dialoogvenster **Verbinden** als eigen kanaal «PaxNet».

1. Kies **Verbinding › Verbinden**, als kanaal «PaxNet» en als station de roepnaam van de node.
2. Aan de prompt `=>` toont `PARMS` de poorten met hun tellers, `HELP` de commando's.
3. Test de connect van buitenaf, via de radio of vanaf een tweede station.

Via dit kanaal ben je zonder wachtwoord [sysop](page:paxnet-sysop#local). Het leidt ook door de node heen: als station kun je elk doel
opgeven dat PaxNet kent.

## Begroeting en teksten {#texts}

De pagina **Teksten** bevat:

| Veld | Gebruik |
|---|---|
| **Begroeting** | staat na «PaxNet» en de versie in de eerste regel |
| **Antwoord op INFO** | locatie, frequenties, beheerder |
| **Antwoord op AKTUELL** | nieuws |
| **Antwoord op HELP** | leeg: lijst met commando's |

Houd de begroeting kort; ze wordt bij elke connect verzonden.

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **SSID van**, **tot** | SSID's van de node, 0 tot 15 |
| **Verbreken na** | minuten zonder verkeer tot de disconnect van een gebruiker, standaard 30, 0 = nooit |
| **Verbindingen per station** | gelijktijdige verbindingen van één station, standaard 16, 0 = onbeperkt |
| **Sysop-wachtwoord** | minstens 20 tekens, zie [Sysop](page:paxnet-sysop#password) |

## Problemen oplossen {#trouble}

«Geen eigen roepnaam voor PaxNet ingevuld»
:   Het veld **Roepnaam (zonder SSID)** is leeg of bevat geen geldige roepnaam.

Stations krijgen op de connect geen antwoord
:   De node luistert alleen naar de SSID's van het bereik. Controleer ook de status van het apparaat en de [monitor](page:monitor).

Stations krijgen een `DM`
:   Op het kanaal ontbreekt **Gebruikers mogen verbinden**, het station staat in de [blokkering](page:paxnet-operation#blocked), of het
    heeft het toegestane aantal verbindingen bereikt.

In plaats van de prompt antwoordt de terminal
:   De roepnaam met deze SSID staat ook onder de eigen roepnamen van Paxon.
