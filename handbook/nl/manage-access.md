De laptop houdt een lijst bij van de computers waarmee hij werkt; de radiocomputer een lijst van de computers die hij toestaat.

## Lijst met computers {#list}

**Beheren** aan het eind van de lijst in de menubalk opent het dialoogvenster **Computers beheren**.

![Het dialoogvenster «Computers beheren»](scene:manage-computers)

- **Korte naam** wijzigt de naam in de menubalk.
- **Omhoog** en **Omlaag** bepalen de volgorde.
- **Verwijderen** wist de vermelding met sleutel van de laptop. Op de radiocomputer blijft de toegang bestaan tot die daar wordt
  geblokkeerd.
- **Toegang wijzigen** vervangt adres, sleutel en relay.

## Toegang wijzigen {#change}

Nodig na een nieuwe sleutel, een nieuw adres of als je de relay later inschakelt:

1. Kies de computer en klik op **Toegang wijzigen**.
2. Plak de nieuwe toegangsregel of wijzig de gegevens onder **Handmatig**.
3. Klik op **OK**. Paxon test de verbinding; is de radiocomputer niet bereikbaar, dan slaat **Toch toepassen** de toegang ongetest op.
4. Sluit **Computers beheren** met **OK**.

Betreft de wijziging de computer waarmee je op dat moment werkt, dan geldt ze vanaf de volgende start van Paxon.

## Toegestane computers {#allowed}

Op de radiocomputer toont **Bereikbaar vanaf andere computers** onder **Toegestane computers** elke gegeven toegang met de datum van de
laatste verbinding.

- **Blokkeren** verbreekt de verbinding van de computer meteen en maakt zijn sleutel ongeldig, ook bij de relay.
- **Computer toestaan** met een bestaande naam maakt een nieuwe sleutel; de oude is dan ongeldig.

Gebruik voor elke computer een eigen naam; hoofdletters en kleine letters maken niet uit. Zo kun je een verloren apparaat blokkeren zonder
de overige toegang te vernieuwen.

## Versies {#versions}

Venster en core wisselen bij het verbinden hun versies uit. Verschillende versies werken samen zolang het protocol overeenkomt. Anders
noemt Paxon beide versies en de kant die moet worden bijgewerkt. Apparaten van een nieuwer soort biedt het venster alleen aan als de core
ze kent; een ouder venster toont ze niet.

| Core op de radiocomputer | Wat te doen |
|---|---|
| ouder dan het venster | Paxon biedt aan de andere kant bij te werken |
| nieuwer dan het venster | [Paxon op de laptop bijwerken](page:updates) |

## Andere kant bijwerken {#update}

Bij een oudere core bevat de lijst met computers de regel «… bijwerken». De radiocomputer downloadt dezelfde versie die op de laptop
draait van GitHub, controleert de checksum, installeert die en start opnieuw. Hij is enkele minuten niet bereikbaar; radioverbindingen
worden verbroken.

| Installatie op de radiocomputer | Bijwerken vanaf de laptop |
|---|---|
| Linux-pakketten, core als dienst van de computer | ja |
| Linux-pakketten, overige werkwijzen | nee; pakketbeheer van de radiocomputer |
| AppImage, macOS | ja |
| Windows, core als dienst van de computer | ja |
| Windows-installatieprogramma, overige werkwijzen | alleen met een open venster op de radiocomputer |
| ZIP, `tar.gz` | nee |

## Problemen oplossen {#trouble}

«Paxon op … kan zichzelf niet bijwerken»
:   De melding noemt de reden, meestal de manier van installeren volgens de tabel hierboven. Werk de radiocomputer met de hand bij.

«… de dienst PaxonCoreUpdate ontbreekt»
:   De Windows-dienst komt uit een oudere versie. Voer op de radiocomputer als administrator `paxon-core --install-service --system` uit.

«… heeft al deze of een nieuwere versie»
:   Het bijwerken is al gebeurd. Paxon maakt weer verbinding nadat de core opnieuw is gestart.
