Deze pagina beschrijft de bediening op afstand in het lokale netwerk. Apparaten en verbindingen draaien op de *radiocomputer*, je bedient
ze vanaf een tweede computer, hier de *laptop*. Op beide is Paxon geïnstalleerd, zo mogelijk in dezelfde versie.

## Radiocomputer instellen {#radio-computer}

1. Klik rechts in de menubalk op de naam van de computer en kies **Bereikbaar vanaf andere computers**.
2. Kies op de pagina **Toegang** de instelling **In het lokale netwerk** en klik op **Toepassen**.
3. Noteer het adres dat eronder verschijnt, op de afbeelding `192.0.2.34`. Een ander adres of een andere poort dan 7040 stel je in onder
   **Meer**.

![Het dialoogvenster «Bereikbaar vanaf andere computers» met een toegestane laptop](scene:remote-access)

Elke computer die toegang krijgt, heeft een eigen sleutel nodig:

4. Klik op **Computer toestaan**.
5. Geef een naam op, bijvoorbeeld `laptop`, en klik op **Toestaan**.
6. Breng de getoonde *toegangsregel* met **Kopiëren** over naar de laptop.

![De toegangsregel voor de laptop als QR-code en als tekst](scene:allow-computer)

::: warning
De toegangsregel bevat de sleutel. Wie hem heeft en het netwerk bereikt, kan onder jouw roepnaam zenden. Breng hem langs een veilige weg
over en verwijder kopieën daarna.
:::

## Laptop instellen {#laptop}

1. Klik rechts in de menubalk op de naam van de computer en kies **Andere computer toevoegen**.
2. Plak de regel onder **Toegangsregel**; van het klembord neemt Paxon hem zelf over. Het veld wordt na het uitlezen leeggemaakt.
3. Klik op **Handmatig** en vul onder **Adres** het adres van de radiocomputer in: `192.0.2.34`. Zonder relay staat het niet in de
   toegangsregel.
4. **Korte naam** bepaalt de naam in de menubalk, bijvoorbeeld `funkpc`; leeg geldt de naam van de andere computer.
5. Klik op **OK**.

![Het dialoogvenster «Andere computer toevoegen» met het adres van de radiocomputer](scene:add-computer)

Paxon test de verbinding. Komt die niet tot stand, dan noemt het dialoogvenster de reden en voegt het de computer desgewenst toch toe.

Paxon wisselt naar de radiocomputer. In de menubalk staat `funkpc` met een wereldbol, de uitvoervensters tonen de tekst van daar. Bij de
volgende start maakt de laptop de verbinding zelf weer.

## Tussen computers wisselen {#switch}

Een klik op de naam van de computer opent de lijst; de eerste regel is je eigen computer. Bestaande radioverbindingen blijven bij het
wisselen behouden.

Paxon moet op de radiocomputer draaien; zie voor het gebruik zonder open venster [Werken zonder venster](page:without-window). Bestanden,
meerdere vensters en onderbroken verbindingen komen aan bod onder [Werken op de andere computer](page:working-remotely).

## Toegang blokkeren {#block}

Kies op de radiocomputer onder **Toegestane computers** de regel en klik op **Blokkeren**. De verbinding wordt meteen verbroken en de
sleutel is ongeldig. Raakt een computer kwijt, doe dit dan direct.

## Problemen oplossen {#trouble}

«De andere computer is niet bereikbaar»
:   Controleer of Paxon op de radiocomputer draait en het adres klopt. De firewall daar moet TCP-poort 7040 uit het lokale netwerk
    toelaten, onder Linux met ufw via `sudo ufw allow 7040/tcp`, onder Windows door toegang in particuliere netwerken toe te staan.

«De andere computer kent deze sleutel niet»
:   De toegang is geblokkeerd of onder dezelfde naam opnieuw gegeven. Sta de computer opnieuw toe en gebruik de nieuwe toegangsregel.

De verbinding lukt na enige tijd niet meer
:   De radiocomputer heeft via DHCP een ander adres gekregen. Stel in de router een vaste toewijzing in.

**OK** is grijs
:   De tekst erboven noemt wat er ontbreekt.
