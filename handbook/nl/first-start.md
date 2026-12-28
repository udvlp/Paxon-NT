Bij de eerste start leg je de taal en het zoeken naar updates vast, daarna de roepnaam en minstens één
[apparaat](page:choose-device).

## Taal {#language}

Paxon neemt de taal van het systeem over als dat Duits of Engels is, en vraagt anders om een van zeven talen: Duits, Engels, Frans,
Italiaans, Nederlands, Portugees en Spaans. Je wijzigt de taal onder **Extra › Taal**, zonder herstart. Paxon gebruikt haar ook voor zijn
teksten aan stations, zoals antwoorden op [afstandscommando’s](page:remote-commands); de
[stationsdatabase](page:stations#general) legt voor afzonderlijke stations een andere vast.
Onder Linux telt de locale `C` als Engels, ook als er geen is ingesteld.

## Zoeken naar nieuwe versies {#consent}

Na je toestemming vraagt Paxon bij elke start en daarna elk uur bij GitHub naar de nieuwste versie. Daarbij worden alleen het
IP-adres en de programmaversie verstuurd. Zonder toestemming vraagt Paxon alleen als je **Info › Zoeken naar updates** kiest; je
wijzigt dit onder **Extra › Instellingen › Geavanceerd**.

::: since 4.0.4066
De vraag staat bij de eerste start in een balk boven de console, tot ze met **Ja** of **Nee** is beantwoord.

![De vraag om toestemming](scene:update-question)
:::

## Eigen roepnamen {#callsign}

1. Kies **Extra › Instellingen**, pagina **Algemeen**.
2. Klik onder **Eigen roepnamen** op **Toevoegen**.
3. Vul onder **Roepnaam** de roepnaam zonder SSID in, bijvoorbeeld `DL1ABC`.
4. Vink onder **SSIDs** de SSID’s aan die Paxon mag gebruiken.
5. Bevestig met **OK**, daarna ook de instellingen.

![De eigen roepnaam met drie SSID’s](scene:own-callsign)

Paxon roept onder deze roepnamen en neemt verbindingen ernaartoe aan.

## SSID’s {#ssid}

De SSID (0 tot 15) maakt deel uit van het AX.25-adres en onderscheidt meerdere stations onder één roepnaam. `DL1ABC` en
`DL1ABC-0` zijn hetzelfde adres.

Een verbinding ligt vast door radiokanaal, bron- en doelroepnaam. Voor meerdere gelijktijdige verbindingen met hetzelfde
tegenstation zijn daarom verschillende eigen SSID’s nodig. Draaien er op hetzelfde kanaal nog andere programma’s onder je roepnaam,
bijvoorbeeld voor APRS, dan hebben ook die een eigen SSID nodig.
