Een *apparaat* is in Paxon een toegang tot een radiokanaal of tot een tegenstation in het netwerk: geluidskaart, TNC, radiomodem,
een ander programma of een IP-traject. Elk soort apparaat heeft een eigen pagina met vereisten, geschikte hardware en parameters.

## Gebruikelijke configuraties {#easy}

*Transceiver zonder TNC*
:   [Soundmodem](page:soundmodem). Bij transceivers met USB-geluidskaart is de USB-kabel genoeg, anders is een interface met
    PTT-sturing nodig.

*Aanwezige TNC*
:   [6PACK](page:sixpack), als daar firmware voor is, anders [KISS](page:kiss). Laag 2 draait dan in Paxon.

*Geen digipeater binnen radiobereik*
:   [AXUDP](page:axudp) via internet of HAMNET. De beheerder van de digipeater moet het traject aan zijn kant invoeren.

## Hardware en soort apparaat {#have}

Het soort apparaat kies je onder **Extra › Instellingen › Apparaten** met **Toevoegen**.

::: since 4.0.4070
Het dialoogvenster beschrijft bij elk soort apparaat voor welke hardware of programma’s het is bedoeld en wat het vereist.
:::

| Hardware of andere kant | Soort apparaat |
|---|---|
| Transceiver met USB-geluidskaart of geluidskaartinterface | `Soundmodem`, zie [Soundmodem](page:soundmodem) |
| TNC met 6PACK, los of in een ring | `6PACK`, zie [6PACK](page:sixpack) |
| TNC2, TNC3, NinoTNC, Mobilinkd en andere TNC’s met KISS | `KISS serieel`, zie [KISS-TNC](page:kiss) |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | `KISS serieel`, zie [Kenwood](page:kiss#kenwood) |
| Digipeater via internet of HAMNET | `AXUDP`, zie [AXUDP](page:axudp) |
| Gebruikers vanaf elk adres, op je eigen digipeater | `AXUDP-gebruikerstoegang`, zie [AXUDP-gebruikerstoegang](page:axudp-users) |
| TNC2 of TNC3 met WA8DED-hostmode | `Hostmode`, zie [Hostmode-TNC](page:hostmode) |
| PACTOR-modem van SCS: DR-9400, DR-7x00, PTC-II | `SCS PACTOR/PR`, zie [PACTOR met SCS-modems](page:pactor) |
| USB-modem AS296 of AS607 van AATiS | `AATiS`, zie [AATiS-modems](page:aatis) |
| PR430, Quansheng UV-K5 V3 met Paxon-Modem | `PR430`, zie [PR430 en UV-K5 V3](page:pr430) |
| TNC7multi in de stand voor FlexNet | `TNC7multi`, zie [TNC7multi](page:tnc7multi) |
| Dire Wolf en andere programma’s met KISS via TCP | `KISS via TCP`, zie [KISS via TCP](page:direwolf) |
| Programma’s met AGWPE-interface | `AGWPE`, zie [AGWPE](page:agwpe) |
| FlexNet32 onder Windows | `PC/FlexNet`, zie [PC/FlexNet](page:flexnet) |
| Andere kant die alleen AXIP ondersteunt | `AXIP`, zie [AXIP](page:axip) |
| TNC-ring met TRKISS | `SRP`, zie [SRP-ring](page:srp) |
| TNC4e in het netwerk | `IPKISS`, zie [IPKISS](page:ipkiss) |

Kent een TNC meerdere modi, kies dan 6PACK boven KISS en KISS boven hostmode. Met 6PACK meldt de TNC DCD en zendtoestand in realtime.
Alleen met 6PACK en KISS zijn alle AX.25-parameters, AX.25 2.2 en de volledige weergave in monitor en linkinspector beschikbaar.

## Meerdere apparaten {#several}

Er kunnen tot 32 apparaten tegelijk draaien. Het radiokanaal kies je bij het opbouwen van de verbinding. Wat meerdere apparaten
kunnen delen, staat onder [Apparaten beheren](page:devices#several).
