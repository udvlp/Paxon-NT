In KISS-modus verzorgt de TNC modem, HDLC en kanaaltoegang, laag 2 draait in Paxon. Bijna alle TNC’s kennen KISS, ook die welke in
sommige transceivers zijn ingebouwd.

::: since 4.0.4070
Dit soort apparaat heet `KISS serieel`; tot en met versie 4.0.4069 was dat `KISS`.
:::

Is er 6PACK-firmware voor de TNC, kies dan liever [6PACK](page:sixpack): de TNC meldt dan DCD en zendtoestand in realtime, en Paxon merkt
of hij antwoordt.

## Geschikte apparaten {#hardware}

| Apparaat | Opmerking |
|---|---|
| TNC2 en nabouw, bijvoorbeeld TNC2C, TNC2H, PacComm Tiny-2, MFJ-1270 | omschakelen met een [sjabloon](page:kiss#kiss-mode) |
| Kantronics KPC-3, KPC-3 Plus, KPC-9612 | omschakelen met `INTFACE KISS` en `RESET` |
| TNC3S en TNC31S | met KISS-software; bij twee modems elk een apparaat met een eigen **KISS-poort** |
| SCS PTC-II, Tracker en DR-7800 | omschakelen met `@K` |
| NinoTNC N9600A | altijd in KISS-modus, 57600 baud via USB |
| Mobilinkd TNC3 en TNC4 | altijd in KISS-modus, via USB |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | ingebouwde TNC, zie [Kenwood](page:kiss#kenwood) |

De gegevens berusten op de documentatie van de fabrikanten; niet elk apparaat is met Paxon NT beproefd.

## Vereisten {#needs}

- TNC met KISS-modus en aansluiting op de transceiver,
- seriële poort of USB-adapter,
- de terminalbaudrate van de TNC.

## Instellen {#setup}

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `KISS serieel`.
2. Kies [**Poort**](page:devices#serial-ports) en **Baudrate**.
3. Start de TNC niet in KISS-modus, vul dan op de pagina **KISS-modus** de omschakelcommando’s in, zie hieronder.
4. Klik op **OK** en dan op **Toepassen**.

## Omschakelen naar KISS-modus {#kiss-mode}

Paxon kan bij het openen van het apparaat commando’s naar de commando-interpreter van de TNC sturen, en opnieuw als de TNC daarnaar
terugvalt:

![De pagina «KISS-modus» met het sjabloon voor een TNC2](scene:kiss-mode)

1. Kies een **Sjabloon**, bijvoorbeeld «TNC2 (TAPR)» of «TNC2 (TheFirmware)».
2. **Invullen** neemt de commando’s ervan over onder **Regels vóór gebruik**. Je kunt ze wijzigen en aanvullen, één commando per regel.
3. **KISS verlaten bij het sluiten** schakelt de TNC aan het eind terug naar de vorige modus.

## Kenwood-transceivers {#kenwood}

TH-D72, TH-D74, TH-D75 en TM-D710 hebben een ingebouwde TNC, die als seriële poort verschijnt.

1. Voeg een apparaat `KISS serieel` met deze poort toe.
2. Kies op de pagina **KISS-modus** het sjabloon van de transceiver.
3. Stel **Databand** en **Radiosnelheid (bit/s)** (1200 of 9600) in en klik op **Invullen**.
4. Klik op **OK** en dan op **Toepassen**.

De frequentie stel je op de transceiver op de databand in. De sjablonen zijn gemaakt volgens de handboeken van Kenwood en nog niet op de
apparaten beproefd; ervaringen zijn welkom.

::: since 4.0.4074
Ook voor de ingebouwde TNC van de TS-2000 is er een sjabloon. De databand en de TNC zelf stel je op de transceiver in:

| Menu | Instelling |
|---|---|
| 46 | databand: MAIN of SUB |
| 47 | radiosnelheid: 1200 of 9600, zoals in het sjabloon |
| 55 | ON schakelt de TNC in, het display toont «PKT» |
| 56 | baudrate van de COM-aansluiting, zoals **Baudrate** in Paxon |

Zolang menu 55 op ON staat, kan geen ander programma de transceiver via de COM-aansluiting besturen.
:::

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **KISS-poort** | radiopoort bij TNC’s met meerdere modems, anders 0; per poort één apparaat |
| **KISS-checksum** | bewaakt het seriële traject: een daar beschadigd frame wordt verworpen en door laag 2 herhaald; de TNC moet dezelfde methode kennen (SMACK, of RMNC zoals bij FlexNet) |
| **TXDELAY** | tijd na het opkomen van de zender in eenheden van 10 ms; 25 is 250 ms |
| **TNC-parameters sturen** | stuurt TXDELAY, persistentie en slottime naar de TNC; zonder vinkje gelden de eigen waarden daarvan |
| **RTS/CTS-handshake** | hardwarematige flowcontrol, alleen als de TNC die ondersteunt |

::: since 4.0.4065
**TNC meldt het einde van de uitzending (ACKMODE)** laat de TNC elk frame bevestigen zodra het is uitgezonden. T1 loopt dan pas vanaf dat
moment, ook als de TNC lang op een vrij kanaal wacht; zonder ACKMODE schat Paxon het uit lengte en radiosnelheid. De TNC moet ACKMODE
ondersteunen, zoals de NinoTNC. Blijven de bevestigingen uit, dan zendt Paxon weer zonder ACKMODE. Samen met een KISS-checksum is het
niet mogelijk. De functie is nog niet met een TNC beproefd.
:::

## Problemen oplossen {#trouble}

«Fout» met de naam van de poort
:   De poort ontbreekt, is door een ander programma bezet, of onder Linux ontbreekt het [recht](page:devices#serial-ports).

**Gereed**, maar geen ontvangst
:   KISS kent geen terugmelding, dus Paxon kan een zwijgende TNC niet herkennen. Controleer baudrate en KISS-modus. Reageert de
    DCD-indicatie van de TNC niet, dan ligt het aan squelch, LF-niveau of kabel.

De zender komt niet op
:   Controleer de PTT-lijn. Houdt de DCD het kanaal voortdurend bezet, dan zendt de TNC niet.
