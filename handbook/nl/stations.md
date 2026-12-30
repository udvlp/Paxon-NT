De stationsdatabase bevat bij elk tegenstation naam, type en notities, en instellingen die ervoor van de algemene afwijken.

![De stationsdatabase met de vermelding DB0XYZ](scene:stations)

## Vermeldingen toevoegen {#add}

1. Kies **Extra › Stations** of **Stations** in de werkbalk.
2. Klik op **Toevoegen** en vul de roepnaam in.
3. Vul rechts de gewenste gegevens aan; ze gelden meteen.

Een vermelding zonder SSID geldt voor alle SSID’s van de roepnaam, tenzij een SSID een eigen vermelding heeft.

::: since 4.0.4062
Is er een verbinding op het actieve kanaal, dan is bij het openen de vermelding van het tegenstation geselecteerd. Heeft het er geen, dan
staat de roepnaam na **Toevoegen** al in het invoerveld.
:::

## Naam, type, notities {#general}

**Naam**
:   Vervangt `%n` in [teksten](page:texts#placeholders) en verschijnt in de tooltip van de roepnaam in het uitvoervenster. Het
    tegenstation kan de naam met `//name` zelf invullen.

**Type**
:   **Terminal**, **Mailbox**, **Digi**, **Convers** of **Cluster**. Met **Automatisch** leidt Paxon het af uit de eerste regels. Van
    het type hangt af of [afstandscommando’s](page:remote-commands) worden uitgevoerd en bestanden
    [automatisch worden ontvangen](page:receive-files#automatic). Wordt het verkeerd herkend, stel het dan hier vast in.

**Notities**
:   Vrije tekst, bijvoorbeeld frequentie, beheerder en commando’s.

**Firewall**
:   Gedrag bij verbindingen van dit station, zie [Inkomende verbindingen](page:incoming#per-station).

**Taal**
:   Taal waarin Paxon zijn teksten aan dit station verzendt: begroeting en afscheid, zolang ze niet gewijzigd zijn, en antwoorden op
    [afstandscommando’s](page:remote-commands). **Zoals Paxon** is de taal van het programma. Eigen teksten blijven zoals ze zijn.

::: since 4.0.4069
Een gewijzigd **Type** werkt meteen, ook voor een bestaande verbinding met precies deze roepnaam.
:::

## Afwijkende instellingen {#own}

De overige pagina’s komen overeen met die van de algemene instellingen, maar gelden alleen voor dit station:

- **Wachtwoorden**: aanmeldingen die Paxon beantwoordt, zie [Wachtwoorden](page:passwords).
- **Teksten**: eigen begroeting en eigen afscheid. Met **Eerst standaardtekst verzenden** wordt eerst de algemene tekst verzonden.
- **Op afstand**: toegestane commando’s.
- **Geluiden**: met **Eigen geluid** afwijkende geluiden, bijvoorbeeld als het station verbinding maakt.

## Vermeldingen verwijderen {#remove}

**Verwijderen** wist het station met alle gegevens na bevestiging. De database maakt deel uit van elke [reservekopie](page:backup).
