Een *apparaat* sluit een radiokanaal of een tegenstation in het netwerk aan. Deze pagina beschrijft wat voor alle soorten apparaten
geldt; de keuze van het soort staat onder [Apparaat kiezen](page:choose-device).

![De lijst met apparaten: twee apparaten zijn gereed, één heeft een fout](scene:devices)

## Apparaten toevoegen {#add}

1. Kies **Extra › Instellingen › Apparaten** en klik op **Toevoegen** (het plusje).
2. Kies het soort apparaat.
3. Stel de eigenschappen in en bevestig met **OK**.
4. Klik op **Toepassen**. Pas nu opent Paxon het apparaat; het resultaat staat in de kolom **Status**.

**Eigenschappen** opent de instellingen opnieuw. Zonder vinkje blijft een apparaat in de lijst staan, maar is het uitgeschakeld.

::: since 4.0.4074
TXDELAY, persistentie, slottime, volledig duplex en de parameters van de pagina **AX.25** gelden vanaf **Toepassen**; bestaande verbindingen
blijven behouden. Bij het soundmodem geldt dat ook voor het **Zendniveau** en het versterken van 2200 Hz. Een AATiS-modem en een TNC met
IPKISS opent Paxon voor TXDELAY, persistentie en slottime opnieuw; hun verbindingen eindigen.

Geen enkel apparaat heeft nog een veld voor TXTAIL; de nalooptijd is altijd 0. Een TNC weet zelf wanneer de laatste bit is uitgezonden; het
soundmodem laat de PTT los zodra de geluidskaart alles heeft afgespeeld.
:::

## Status {#status}

| Status | Betekenis |
|---|---|
| **Gereed** | apparaat geopend |
| **Fout** | met de oorzaak, zie [Problemen oplossen](page:help#devices) |
| **Uitgeschakeld** | geen vinkje |
| **Inactief** | nieuw toegevoegd, nog niet met **Toepassen** geopend |

Het antennesymbool rechts in de menubalk vat de status samen en opent deze pagina.

**Gereed** slaat op de poort naar het apparaat, niet op het radiotraject. Bij KISS en AXUDP merkt Paxon een zwijgende andere kant niet
op, omdat beide protocollen geen terugmelding kennen.

## Controleren {#check}

::: since 4.0.4066
**Controleren** toont wat Paxon over het gekozen apparaat kan vaststellen zonder te zenden, en houdt dat bij. Onder de lijst staat wat er
bij het gekozen punt te doen is. Het apparaat wordt gecontroleerd zoals het het laatst met **Toepassen** is ingesteld.

![Controle van een soundmodem waarvan de opname overstuurd is](scene:port-check)

| Punt | Wat wordt gecontroleerd |
|---|---|
| **Apparaat** | of de interface, geluidskaart of netwerkverbinding geopend is |
| **TNC** | of de TNC antwoordt; bij KISS en IPKISS blijkt dat pas uit een ontvangen frame |
| **Niveau** | bij het soundmodem of het laatste frame minstens -30 dB had en de opname niet stil of overstuurd is |
| **Kanaal** | of het kanaal al minstens 3 minuten zonder pauze bezet is |
| **Beschadigd** | bij het soundmodem het aandeel beschadigde frames, hoogstens 20 %; vanaf 20 frames |
| **Gehoord** | het aantal stations in het laatste uur |
| **Zendduur** | of Maxframe frames van 256 bytes hoogstens 10 s duren, maar langer dan TXDELAY |

**open** betekent dat het punt (nog) niet te beoordelen is.

De apparaten melden niet of de PTT schakelt. Dat blijkt uit het antwoord op een ping: vul een station in en klik op **Ping zenden**. Paxon
zendt dan een TEST-frame, zie [Ping](page:heard-follow#ping). Hostmode-TNC’s en PC/FlexNet kunnen dat niet.
:::

## Naam {#name}

Elk apparaat kan in zijn eigenschappen een **Naam** krijgen, bijvoorbeeld «70 cm» of de roepnaam van de digipeater. Die staat in de lijst
achter de status en in het dialoogvenster **Verbinden** in plaats van de seriële poort of het adres; bij hostmode en PC/FlexNet volgt hij op
de naam van het radiokanaal. Een nieuwe naam geldt vanaf **Toepassen**, bestaande verbindingen blijven behouden.

## Volgorde {#order}

De pijlknoppen wijzigen de volgorde. Die bepaalt de plaats in het dialoogvenster **Verbinden** en het apparaatnummer in
de monitor, beginnend met `0`, tenzij het radiokanaal een ander [poortnummer](page:paxnet-ports#numbers) heeft gekregen.

::: since 4.0.4070
Een apparaat kun je ook met de muis naar een andere plaats in de lijst slepen. `Esc` breekt het slepen af.
:::

## Meerdere apparaten {#several}

Er zijn tot 32 apparaten mogelijk. Samen gebruiken kunnen

- meerdere AXUDP-apparaten één lokale UDP-poort, bij verschillende tegenstations,
- meerdere KISS-, 6PACK- of SRP-apparaten één seriële poort, met verschillende nummers maar dezelfde baudrate en dezelfde
  RTS/CTS-handshake,
- meerdere soundmodems één [geluidskaart](page:soundmodem#shared), bijvoorbeeld twee transceivers op het linker- en rechterkanaal, of
  1200 en 9600 bit/s op één.

Andere programma’s kunnen een seriële poort die Paxon heeft geopend, niet tegelijk gebruiken. Daarvoor heeft Paxon een
[KISS- en een AGWPE-server](page:other-programs).

::: since 4.0.4074
Horen twee apparaten hetzelfde radiokanaal, bijvoorbeeld een soundmodem en de TNC van een portofoon, dan antwoordt er maar één. Een verbinding
blijft bij het apparaat dat de connect heeft aangenomen; het andere luistert mee. Hoort het eerste het tegenstation niet meer, dan neemt het
andere de derde connect ervan aan. Paxon herkent het gemeenschappelijke kanaal doordat beide dezelfde frames ontvangen; in te stellen is er
niets. Uitgezonderd zijn apparaten met een eigen laag 2 (hostmode, FlexNet), omdat die zelf antwoorden.
:::

## Seriële poorten {#serial-ports}

De eigenschappen tonen de aanwezige poorten. Een USB-adapter vind je door de lijst vóór en na het insteken te vergelijken.

::: since 4.0.4074
Een apparaat dat je insteekt terwijl de eigenschappen open zijn, verschijnt na enkele seconden vanzelf in de lijst, ook geluidskaarten,
geluidschips voor de PTT en de modems van AATiS.
:::

| Systeem | Voorbeeld |
|---|---|
| Linux | `/dev/ttyUSB0`, `/dev/ttyACM0` |
| macOS | `/dev/cu.usbserial-1420` |
| Windows | `COM3` |

Onder Linux moet de gebruiker lid zijn van de groep `dialout` (Arch Linux: `uucp`). De wijziging geldt vanaf de volgende aanmelding:

```
sudo usermod -aG dialout $USER
```

## AX.25-parameters {#ax25}

Bij apparaten waarvan laag 2 in Paxon draait, bevatten de eigenschappen de pagina **AX.25**. De parameters en hun werking worden
beschreven onder [AX.25 en linkinspector](page:ax25).

## Kalibreren {#calibrate}

**Kalibreren** zendt een minuut lang of tot **Stoppen** een testsignaal uit om de zwaai in te stellen. Het is beschikbaar bij
[6PACK](page:sixpack#calibrate), SRP en PR430, als het apparaat draait. Bij de soundmodem kun je het
[testsignaal](page:soundmodem#test-signals) kiezen.

## Extensies {#extensions}

::: since 4.0.4067
Een *extensie* voegt een modem toe dat niet bij Paxon hoort. Het is een map met een programma voor elk besturingssysteem:

1. Maak in de [map met de instellingen](page:reference#files) de map `extensions` aan als die nog niet bestaat.
2. Kopieer de map van de extensie erin en open **Extra › Instellingen** opnieuw.
3. De extensie staat nu met haar naam onder **Toevoegen**. Haar eigen instellingen staan op de eerste pagina van de eigenschappen.

Het programma draait met de rechten van Paxon. Gebruik alleen extensies waarvan je de herkomst vertrouwt.

Een [back-up](page:backup) bevat geen extensies.
:::

## Apparaten verwijderen {#remove}

**Verwijderen** (het kruisje) wist het gekozen apparaat. Verbindingen daarover eindigen met **Toepassen**.
