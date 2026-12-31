Het Paxon-venster draait ook als webpagina in de browser van een computer: [desktop.paxon.app](https://desktop.paxon.app/). Er wordt niets
geïnstalleerd. Bediening en dialoogvensters zijn die van het geïnstalleerde venster; apparaten en verbindingen bedient de core op de
*radiocomputer*. Voor telefoon en tablet is er in plaats daarvan de app [Paxon Remote](https://remote.paxon.app/).

## Vereisten {#needs}

- Een actuele desktopbrowser met JavaScript en WebAssembly.
- Op de radiocomputer Paxon NT vanaf versie 4.0.4037. De core draait daar ook [zonder venster](page:without-window) door.
- Een weg via `wss://`, in de regel de [relay](page:relay). Een via HTTPS geladen pagina mag geen onversleutelde WebSockets (`ws://`) naar
  andere computers openen; met een adres in het [lokale netwerk](page:lan) komt daarom geen verbinding tot stand.

## Toegang instellen {#setup}

Op de radiocomputer:

1. [Schakel de relay in](page:relay#radio-computer).
2. Klik onder **Bereikbaar vanaf andere computers** op **Computer toestaan**, geef een naam op, bijvoorbeeld `browser-laptop`, en klik op
   **Toestaan**.
3. Breng de toegangsregel `paxon://connect?…` over naar de computer met de browser.

In de browser:

4. Open [desktop.paxon.app](https://desktop.paxon.app/). Het dialoogvenster **Andere computer toevoegen** verschijnt.
5. Plak de regel met `Ctrl+V` onder **Toegangsregel**. De pagina neemt hem niet zelf van het klembord over.
6. Klik op **OK**. Paxon test de verbinding en wisselt naar de radiocomputer.

Daarna maakt de pagina zelf verbinding met de laatst gekozen computer. Meer computers voeg je net als in het geïnstalleerde venster
[rechts in de menubalk](page:working-remotely#switch) toe.

Je kunt de toegangsregel ook na een `#` aan het adres toevoegen: `https://desktop.paxon.app/#paxon://connect?…`. De browser stuurt dit deel niet
naar de webserver, en de pagina haalt het meteen uit de adresbalk.

::: warning
De toegangsregel bevat de sleutel en geeft [volledige toegang](page:remote-overview#security). Geef het adres nooit door met de regel erachter
en maak er geen bladwijzer van. Elke browser krijgt een eigen toegang, zodat je hem afzonderlijk kunt blokkeren.
:::

## Opgeslagen gegevens {#storage}

De instellingen van het venster, de invoervakken, de lijst met computers en hun sleutels staan in de lokale opslag van de browser. Worden de
websitegegevens gewist, dan zijn ze weg; de gegevens van de radiocomputer blijven onaangetast.

Op de computer van iemand anders:

1. Open de pagina in een privévenster en sluit dat na gebruik.
2. Blokkeer daarna de toegang op de radiocomputer onder **Toegestane computers**; zie [Toegang](page:manage-access#allowed).

## Sluiten en onderbreking {#interrupted}

De radioverbindingen houdt de core vast. Ze blijven bestaan als je de pagina sluit of opnieuw laadt of als het netwerk uitvalt, mits de core
[zonder venster doordraait](page:without-window). Na een onderbreking maakt de pagina zelf opnieuw verbinding; de uitvoervensters tonen dan de
intussen ontvangen tekst. Regels die je tijdens de onderbreking invoert, worden [niet verzonden](page:working-remotely#interrupted).

Per browser is Paxon maar in één tabblad actief. Een tweede tabblad biedt met «Hier gebruiken» aan het venster over te nemen; het eerste geeft
het dan af.

## Verschillen met het geïnstalleerde venster {#differences}

| Functie | In de browser |
|---|---|
| Dialoogvensters | kaders binnen de pagina |
| [Bestanden verzenden](page:send-files) | bestandskeuze van de browser, of slepen naar het venster |
| Ontvangen bestanden | blijven in de ontvangstmap van de radiocomputer; ophalen met [«Bestanden op …»](page:working-remotely#fetch) |
| Bestanden die het venster opslaat (tekst van een uitvoervenster, [opname](page:monitor#record), opgehaalde bestanden) | downloads van de browser |
| **Plakken** in het contextmenu | de browser vraagt om toestemming; `Ctrl+V` heeft die niet nodig |
| Geluiden | pas na de eerste klik in de pagina; een eigen geluidsbestand van meer dan 1 MB blijft alleen tot je de pagina sluit |
| Meldingen | na toestemming; de browser vraagt die bij het inschakelen of bij de eerste melding |
| Toetsen van de browser | `Ctrl+W`, `Ctrl+N` en `Ctrl+T` bereiken Paxon niet |
| Bijwerken | niet nodig; de pagina is altijd de nieuwste versie en laadt voor een core met een ouder protocol de versie die daarbij past |

Niet inbegrepen zijn:

- een eigen core met apparaten en het instellen van diensten,
- de [reservekopie](page:backup) en het zoeken naar nieuwe versies,
- het ondertekenen met [PGP](page:pgp); ontvangen handtekeningen controleert nog steeds de radiocomputer,
- het [bijwerken van de andere kant](page:manage-access#update).

## Problemen oplossen {#trouble}

«De andere computer is niet bereikbaar»
:   De radiocomputer staat uit of is niet aangemeld bij de relay, of de toegang bevat alleen een adres. Schakel de relay in, sta de browser
    daarna onder dezelfde naam opnieuw toe en gebruik de nieuwe toegangsregel.

«De toegangsregel bevat geen relay…»; **OK** blijft grijs
:   Bij het toestaan was de relay op de radiocomputer niet ingeschakeld. Schakel de relay in, sta de browser daarna onder dezelfde naam opnieuw
    toe en gebruik de nieuwe toegangsregel.

«De andere computer kent deze sleutel niet»
:   De toegang is geblokkeerd of onder dezelfde naam opnieuw gegeven. Sta de browser opnieuw toe.

«Paxon op de andere computer is te oud …»
:   Op de radiocomputer draait een versie van vóór 4.0.4037. Werk die daar bij.

«Paxon is al open in een ander tabblad.»
:   «Hier gebruiken» haalt het venster naar dit tabblad.

«Paxon is door een fout gestopt.»
:   «Opnieuw laden» start het venster opnieuw. De radioverbindingen blijven bestaan.

De pagina vraagt bij elk openen om toegang
:   De browser wist de websitegegevens bij het sluiten, of het venster is een privévenster.

Geen geluiden of meldingen
:   Klik één keer in de pagina. Controleer in de instellingen van de browser of de pagina meldingen mag tonen en geluid mag afspelen.
