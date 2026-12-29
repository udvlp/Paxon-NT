Standaard stopt Paxon met het laatste venster. Voor bediening op afstand of onbemand gebruik kan de core daar onafhankelijk van draaien.

## Werkwijze vastleggen {#modes}

1. Klik rechts in de menubalk op de naam van de computer en kies **Bereikbaar vanaf andere computers**.
2. Kies op de pagina **Werken zonder venster** een van de vier werkwijzen.
3. Klik op **OK** of **Toepassen**.

![De pagina «Werken zonder venster» met de vier werkwijzen](scene:without-window)

**alleen zolang er een venster open is**
:   Standaard. Bij het afsluiten bewaart Paxon open verbindingen en zet ze bij de volgende start voort, als het tegenstation de link nog
    vasthoudt. Is [PaxNet](page:paxnet-overview) ingeschakeld, dan draait de core door tot je je afmeldt.

**na het sluiten door, tot je je afmeldt**
:   De core blijft na het laatste venster op de achtergrond actief. Een nieuw venster neemt de bestaande verbindingen over.

**vanaf je aanmelding, ook zonder venster (dienst voor jou)**
:   De core start met je aanmelding en gebruikt instellingen, rechten en geluidskaart van je gebruikersaccount.

**vanaf de start van de computer, ook zonder aanmelding (dienst van de computer)**
:   De core start met het systeem. Deze werkwijze past bij een radiocomputer waarop niemand zich aanmeldt.

«Nu» toont daaronder de actuele werkwijze, de looptijd en het aantal vensters. Bij het wisselen van werkwijze verwijdert Paxon de vorige
dienst; de gegevens daarvan blijven bewaard.

## Dienst voor jou {#user-service}

| Systeem | Uitvoering |
|---|---|
| Linux | systemd-unit `paxon-core.service` van de gebruiker |
| macOS | LaunchAgent `app.paxon.core`, in de systeeminstellingen onder de inlogonderdelen |
| Windows | taak bij het aanmelden |

systemd beëindigt de diensten van een gebruiker met zijn laatste sessie. Moet de core daarna doordraaien, voer dan
`loginctl enable-linger` uit.

## Dienst van de computer {#system-service}

Het instellen vereist beheerdersrechten. De dienst werkt onder een eigen account en neemt instellingen, stations en teksten over in zijn
gegevensmap:

| Systeem | Gegevensmap | Toegang voor vensters van deze computer |
|---|---|---|
| Linux | `/var/lib/paxon` | leden van de groep `paxon` |
| macOS | `/Library/Application Support/Paxon NT` | leden van de groep `_paxon` |
| Windows | `%ProgramData%\Paxon NT` | de gebruiker die de dienst heeft ingesteld |

Onder Linux en macOS neemt Paxon je account op in de groep; dat werkt nadat je je opnieuw hebt aangemeld. De ontvangstmap en de map van de
afstandscommando’s staan bij de dienst ook in de gegevensmap (`received` voor ontvangen bestanden).

Heeft de dienst nog gegevens van een eerdere installatie, dan vraagt Paxon of de huidige daarvoor in de plaats komen. De vervangen gegevens
blijven in de submap `before <datum>` van de gegevensmap, ook de sleutels van andere computers; de dienst kent die dan niet meer.

Een venster met het standaard-instellingenbestand werkt daarna met de draaiende dienst, in plaats van een eigen core te starten. Onder
Windows heet de dienst `PaxonCore`, draait onder `LocalService` en krijgt de firewallregel «Paxon NT Core» voor particuliere netwerken en
domeinnetwerken.

::: warning
Onder macOS krijgt een dienst van de computer geen toegang tot de microfoon. Met de [soundmodem](page:soundmodem) is daar **vanaf je
aanmelding, ook zonder venster** nodig. Onder Linux benadert de dienst de geluidskaart rechtstreeks via ALSA; is die door een
desktopsessie bezet, kies dan ook de dienst voor je eigen account.
:::

Het instellen kan alleen met het standaard-instellingenbestand, niet in een venster dat met `--config` is gestart en niet vanuit een
AppImage.

## Vraag bij het afsluiten {#exit}

Stopt de core met het venster en is er nog een verbinding, dan vraagt Paxon bij het sluiten wat er moet gebeuren:

- **Op de achtergrond doorgaan** houdt de verbindingen zonder venster in stand.
- **Afsluiten** bewaart ze voor de volgende start.

**Niet meer vragen** neemt het antwoord blijvend over. Bij doorgaan op de achtergrond komt dat overeen met de tweede werkwijze.

## Core stoppen {#stop}

**Paxon volledig afsluiten** op dezelfde pagina stopt de core en alle vensters, ook die op andere computers verliezen hun verbinding. Een
ingestelde dienst start weer met de volgende aanmelding of de volgende start van de computer.

## Problemen oplossen {#trouble}

«Je gebruikersaccount mag er niet mee werken»
:   Het account is niet in de groep van de dienst opgenomen, of je hebt je daarna nog niet opnieuw aangemeld.

De dienst start niet
:   De oorzaak staat in `paxon-core.log` in de gegevensmap, onder Linux ook in `journalctl -u paxon-core`, onder macOS in het
    systeemlogboek, onder Windows in Logboeken onder de bron `PaxonCore`. Daar staan ook afgewezen verbindingen.

De seriële poort is in de dienst niet toegankelijk
:   Onder Linux moet het account `paxon` bij de groep van het apparaat horen, meestal `dialout`: `sudo usermod -aG dialout paxon`, daarna
    `sudo systemctl restart paxon-core`.
