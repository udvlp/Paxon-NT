Meldingen en veelvoorkomende problemen met hun oorzaken. Wat bij een bepaald apparaat hoort, staat aan het eind van de pagina ervan.

## Programmastart {#start}

«Paxon kan niet starten (…)»
:   Tussen haakjes staat de oorzaak. **Logbestand openen** toont de meldingen ervoor, **Opnieuw proberen** start nog een keer. Helpt geen
    van beide, maak dan een [diagnosepakket](page:backup#diagnosis) en [meld de fout](page:help#report).

«De installatie van Paxon is onvolledig: … ontbreekt.»
:   Bij het venster hoort een tweede programma in dezelfde map. Het is niet mee uitgepakt of verplaatst, of een virusscanner heeft het
    verwijderd. [Installeer](page:install) Paxon opnieuw.

«De gegevensmap … is al in gebruik»
:   Een andere Paxon gebruikt dezelfde map, bijvoorbeeld in de sessie van een andere gebruiker of met een tweede instellingenbestand in
    dezelfde map. Sluit die af, of zet het tweede [instellingenbestand](page:reference#command-line) in een eigen map.

«Op deze computer draait Paxon al in een nieuwere versie»
:   Op de computer zijn twee versies geïnstalleerd, bijvoorbeeld een oude AppImage naast een pakket. Start de nieuwere of
    [werk de oudere bij](page:updates).

Paxon start zonder je instellingen
:   Het instellingenbestand was niet leesbaar. Paxon heeft het als `paxon.toml.broken` opzijgezet en begint met de standaardwaarden. Zet een
    [reservekopie](page:backup#restore) terug, of verbeter het bestand en geef het zijn naam terug terwijl Paxon is afgesloten.

## Verbinding maken {#connecting}

**Verbinden...** zonder resultaat
:   Het `SABM` blijft onbeantwoord. Kijk in de [monitor](page:monitor) of je het tegenstation ontvangt, controleer daarna frequentie,
    offset, roepnaam met SSID, PTT en zwaai.

«Verbindingsfout. Verbinding met … verbroken»
:   De pogingen zijn op, omdat het tegenstation niet meer heeft bevestigd.

«Bezet. Verbinding met … verbroken»
:   Het tegenstation heeft met `DM` geweigerd: geen vrij kanaal, onbekende SSID of toegang geblokkeerd.

«Geen apparaat aanwezig.»
:   Onder **Extra › Instellingen › Apparaten** staat geen apparaat, zie [Apparaat kiezen](page:choose-device).

«Alle kanalen zijn bezet.»
:   Verbreek een verbinding of verhoog onder **Extra › Instellingen › Algemeen** het aantal **Kanalen**.

«Geen vrije SSID beschikbaar.»
:   Met alle vrijgegeven SSID’s bestaan al verbindingen met dit tegenstation. Geef bij de roepnaam er meer vrij.

## Apparaten {#devices}

De oorzaak staat onder **Extra › Instellingen › Apparaten** in de kolom **Status**.

«Geen poort ingevuld»
:   Kies in de **Eigenschappen** de seriële poort.

«COM3: …» of «/dev/ttyUSB0: …»
:   De poort kan niet worden geopend; erachter staat de melding van het besturingssysteem. Of ze ontbreekt, of een ander programma houdt ze
    bezet (Windows: «Toegang geweigerd»), of onder Linux ontbreekt het [recht](page:devices#serial-ports).

«TNC antwoordt niet»
:   Controleer voeding, kabel, baudrate en of het soort apparaat bij de firmware van de TNC past.

«… bezet door een ander apparaat met andere instellingen»
:   Twee apparaten gebruiken dezelfde poort met een verschillende baudrate of RTS/CTS-handshake.

«Geluidsapparaat … niet gevonden»
:   De geluidskaart ontbreekt of heeft een andere naam, zie [Soundmodem](page:soundmodem#trouble).

«Geen tegenstation ingevuld», «Adres … niet gevonden»
:   Controleer het adres van het [AXUDP](page:axudp#trouble)-apparaat.

«De server antwoordt niet (gebruiker en wachtwoord controleren)»
:   De [AGWPE](page:agwpe#trouble)-server draait niet of verlangt een aanmelding.

«KISS via TCP» wordt niet gereed
:   Dire Wolf draait niet, of de `KISSPORT` ervan komt niet overeen met de ingevulde poort, zie [KISS via TCP](page:direwolf#trouble).

## Gebruik {#daily}

Tekens met accenten worden verkeerd weergegeven
:   Wijzig voor de verbinding **Verbinding › Tekenset**, zie [Tekenset](page:reading-writing#charset).

Eigen tekst verschijnt dubbel
:   Het tegenstation zendt een echo. Schakel **Verbinding › Lokale echo** uit.

De monitor blijft leeg
:   Controleer het filter in de statusbalk ervan, daarna squelch, niveau en poort van het apparaat.

`//help` blijft onbeantwoord
:   Het tegenstation staat als mailbox of digipeater in de database. Zet het type op **Terminal**, zie [Stations](page:stations#general).

Een bestand wordt niet ontvangen
:   Zie [Bestanden ontvangen](page:receive-files#trouble).

Het venster is onder Linux te klein of te groot
:   Onder Wayland geldt de schaal van het beeldscherm, onder X11 de letterresolutie `Xft.dpi` van de desktop (120 is 125 %, 192 is 200 %),
    zonder die waarde 100 %. De omgevingsvariabele `WINIT_X11_SCALE_FACTOR` legt de factor vast, bijvoorbeeld `2`; met `randr` volgt hij de
    grootte van het beeldscherm. `paxon.log` noemt de factor en waar die vandaan komt.

## Algemene vragen {#questions}

Naast Paxon 3 gebruiken
:   Beide programma’s kunnen geïnstalleerd zijn en tegelijk draaien, maar niet dezelfde poort gebruiken. Zie
    [Overstappen van Paxon 3](page:from-paxon3).

Licentie
:   Paxon NT is vrije software, de broncode staat op [GitHub](https://github.com/udvlp/Paxon-NT).

`paxon-core`
:   Het proces dat apparaten en verbindingen bedient. Het start en stopt met het programma.

Gegevens naar internet
:   Alleen via apparaten zoals [AXUDP](page:axudp), bij het zoeken naar [nieuwe versies](page:updates#automatic) en, indien ingesteld, naar
    een [Paxon op een andere computer](page:remote-overview). De handleiding opent je browser.

Mobiele apparaten
:   De app Paxon Remote bedient een Paxon op een andere computer.

Paxon in de browser
:   Het venster draait ook in een desktopbrowser en bedient dan een Paxon op een andere computer; zie
    [Het venster in de browser](page:browser).

## Afkortingen {#glossary}

AFSK, FSK
:   (Audio) Frequency Shift Keying. AFSK verschuift LF-tonen (300 en 1200 bit/s), FSK volgens G3RUH rechtstreeks de draaggolf
    (9600 bit/s).

DAMA
:   Demand Assigned Multiple Access: de digipeater wijst de stations door polling het kanaal toe.

DCD
:   Data Carrier Detect, de herkenning van een bezet kanaal.

FEC
:   Voorwaartse foutcorrectie, bij packet radio FX.25 en IL2P.

FRACK, T1
:   Wachttijd op een bevestiging tot de herhaling.

HAMNET
:   IP-netwerk van zendamateurs over eigen radioverbindingen.

Maxframe
:   Hoogste aantal onbevestigde I-frames.

Persistentie, slottime
:   Kanaaltoegang volgens p-persistentie: bij een vrij kanaal wordt met de kans (persistentie + 1) / 256 gezonden, anders na een slottime
    opnieuw beslist.

SRTT
:   Smoothed Round Trip Time, afgevlakte round-trip time; Paxon leidt daaruit T1 af.

TXDELAY, TXTAIL
:   Tijd tussen het opkomen van de zender en het eerste frame, en de tijd dat de zender na het laatste frame in de lucht blijft.

## Een fout melden {#report}

1. Noteer de versie onder **Info › Over**.
2. Sla onder **Bestand › Reservekopie** een [diagnosepakket](page:backup#diagnosis) op.
3. Beschrijf op [GitHub](https://github.com/udvlp/Paxon-NT/issues) het verloop, het verwachte en het werkelijke gedrag en de precieze tekst
   van de melding.

Het diagnosepakket bevat roepnamen en adressen en hoort niet in een openbare melding. Vermeld alleen dat je het hebt.
