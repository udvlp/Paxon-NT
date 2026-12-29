::: since 4.0.4068
Een PACTOR-modem van SCS brengt Paxon op de korte golf: PACTOR en packet zijn twee radiokanalen van één apparaat. Paxon herkent zelf het type van
het modem en bereikt het via de seriële poort, USB of het netwerk.
:::

## Geschikte apparaten {#hardware}

| Apparaat | Radiokanalen |
|---|---|
| DR-9400 | `DR-9400 Packet` en `DR-9400 PACTOR`; ook via het netwerk |
| DR-7000, DR-7400, DR-7800 | een packet- en een PACTOR-poort |
| PTC-II, PTC-IIpro, PTC-IIe, PTC-IIex, PTC-IIusb | PACTOR en de packetpoorten van de ingebouwde modems |

De gegevens berusten op de documentatie van de fabrikant; de DR-modems zijn nog niet met Paxon NT beproefd. Tracker en DSP TNC hebben geen
PACTOR; gebruik die met [KISS](page:kiss) of in [hostmode](page:hostmode).

## Vereisten {#needs}

- modem met WA8DED-hostmode in de firmware, bij SCS af fabriek,
- seriële poort, USB of bij de DR-9400 een netwerkverbinding,
- de baudrate waarop het modem is ingesteld.

## Instellen {#setup}

![De eigenschappen van een PACTOR-modem](scene:pactor)

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `SCS PACTOR/PR`.
2. Kies onder **Aansluiting** de [seriële poort](page:devices#serial-ports), of vul het adres van de DR-9400 met poort 3000 in, bijvoorbeeld
   `pxdragon-lan:3000`, via wifi `pxdragon-wlan:3000`.
3. Kies bij een seriële verbinding de **Baudrate**; standaard is 38400 baud.
4. Klik op **OK** en dan op **Toepassen**.

Is het modem **Gereed**, dan noemt het venster de radiokanalen met het herkende type. Een modem dat al als `Hostmode` is ingesteld, werkt
ongewijzigd verder; ook na de overstap naar `SCS PACTOR/PR` blijven de ID’s van de radiokanalen gelijk.

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **Modulatie (packet)** | `R300` en `R600` zijn Robust Packet op de korte golf, `1200` AFSK, `9600` FSK; **ongewijzigd** laat de instelling van het modem staan |
| **TXDELAY (packet, ms)** | vertraging na het inschakelen van de zender, tot 30000 ms; 0 laat de instelling van het modem staan |
| **PACTOR-verbindingen van andere stations meelezen** | Listen Mode op het PACTOR-kanaal |
| **Initialisatie**, **Deïnitialisatie** | verdere commando’s in hostmode, zie [Hostmode-TNC](page:hostmode#init) |

Modulatie en TXDELAY stelt Paxon alleen bij de DR-modems in. Bij de PTC-II horen de commando’s daarvoor in de **Initialisatie**. Ook daar verwacht de
DR-9400 tijden in milliseconden.

## Verbinden {#connect}

Kies in het venster **Verbinden** het radiokanaal voor PACTOR of voor packet. Tijdens een PACTOR-verbinding regelen twee commando’s de
zendrichting:

| Commando | Toets | Werking |
|---|---|---|
| **Verbinding › Pactor › ChangeOver** | `Ctrl+Y` | draagt de zendrichting over zodra alles is verzonden |
| **Verbinding › Pactor › BreakIn** | `Ctrl+B` | neemt de zendrichting over van het tegenstation |

## Problemen oplossen {#trouble}

«TNC antwoordt niet»
:   Controleer voeding, kabel en **Baudrate**, in het netwerk adres en poort. Geen ander programma mag het modem bezet houden.

Een ander programma herkent het DR-modem niet meer
:   Paxon schakelt bij het openen de PTC-II-compatibiliteit uit (`PTCC 0`), zodat het modem zijn type noemt; programma’s als AirMail hebben die
    nodig. Het wordt niet opgeslagen: zet het modem uit en weer aan, of voer in terminalmodus `PTCC 1` in.

In PACTOR komt geen verbinding tot stand
:   Controleer frequentie, zijband en audioniveau op de transceiver; Paxon stelt die niet in.
