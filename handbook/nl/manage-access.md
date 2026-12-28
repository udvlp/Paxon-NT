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

::: since 4.0.4061
**Bereikbaar vanaf andere computers** gaat ook vanaf de laptop open terwijl die met de radiocomputer werkt; de titel noemt diens naam.
Netwerkadres, relay, KISS- en AGWPE-server en de toegestane computers zijn dan die van de radiocomputer. Elke toegestane computer kan andere
toestaan en blokkeren. Controleer daarom na het verlies van een apparaat of de lijst onbekende vermeldingen bevat.

Paxon vraagt om bevestiging voordat de laptop zichzelf buitensluit:

- Het netwerkadres of de relay waarover hij verbonden is, wordt gewijzigd of uitgeschakeld.
- Paxon op de radiocomputer moet met het laatste venster of meteen stoppen.
- Zijn eigen toegang wordt geblokkeerd of krijgt een nieuwe sleutel.

Om computers vanaf de laptop toe te staan en te blokkeren, heeft de core op de radiocomputer minstens versie 4.0.4061 nodig. Diensten stel je
op de radiocomputer zelf in.
:::

## Versies {#versions}

Venster en core wisselen bij het verbinden hun versies uit. Verschillende versies werken samen zolang het protocol overeenkomt. Anders
noemt Paxon beide versies en de kant die moet worden bijgewerkt. Apparaten van een nieuwer soort biedt het venster alleen aan als de core
ze kent; een ouder venster toont ze niet.

| Core op de radiocomputer | Wat te doen |
|---|---|
| ouder dan het venster | Paxon biedt aan de andere kant bij te werken |
| nieuwer dan het venster | [Paxon op de laptop bijwerken](page:updates) |

## Andere kant bijwerken {#update}

Bij een oudere core verschijnt in de menubalk, links van de computer, een gemarkeerde knop met «Core» en de versie van de laptop. Een klik
erop werkt de andere kant bij. «… bijwerken» in de lijst met computers doet hetzelfde.

De radiocomputer downloadt dezelfde versie die op de laptop draait van GitHub, controleert de checksum, installeert die en start opnieuw.
Hij is enkele minuten niet bereikbaar; radioverbindingen zet hij daarna voort.

::: since 4.0.4066
Terwijl de andere kant installeert, is de knop grijs.
:::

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
