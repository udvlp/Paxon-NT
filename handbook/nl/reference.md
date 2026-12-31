Toetsen, [mappen en bestanden](page:reference#files) en [opdrachtregelopties](page:reference#command-line). Onder macOS komt `Cmd` overeen
met `Ctrl`.

## Kanalen {#channels}

| Toets | Werking |
|---|---|
| `F1` tot `F10` | kanaal 1 tot 10 |
| `Shift` en `F1` tot `F10` | kanaal 11 tot 20 |
| `Ctrl` en `F1` tot `F10` | kanaal 21 tot 30 |
| `F12` | monitor en gehoorde stations |
| `Esc` | opdrachtregel: `c DB0XYZ` verbindt, `d` verbreekt |

## Invoervak {#input}

| Toets | Werking |
|---|---|
| `Enter` | verzendt de regel waarin de cursor staat |
| `Ctrl` en `Enter` | nieuwe regel zonder te verzenden |
| `Ctrl`, `Shift` en `Enter` | verzendt de regel zonder afsluitende CR |
| `Ctrl` en `1` tot `9` | verzendt tekstblok 1 tot 9 |
| `Ctrl`, `Shift` en `1` tot `0` | voegt tekstblok 1 tot 10 in het invoervak in |

## Uitvoervenster {#output}

| Toets | Werking |
|---|---|
| `Tab` | van het uitvoervenster naar het invoervak |
| `Shift` en `Tab` | van het invoervak naar het uitvoervenster |
| `Page Up`, `Page Down` | een pagina terug of verder |
| `Ctrl` en `Page Up`, `Page Down` | een regel terug of verder |
| `Ctrl` en `Home`, `End` | naar het begin of het einde |
| `Ctrl` en `F` | zoeken |
| `Ctrl` en `G` | volgende zoeken |
| `Ctrl` en `+`, `-` | grotere of kleinere letter |
| `Ctrl` en `0` | ingestelde lettergrootte |
| `Ctrl` en `E` | lokale echo aan of uit |
| `Ctrl` en `H` | toont gegevens over de verbinding |

## Mailboxlijsten {#mailbox}

| Toets | Werking |
|---|---|
| `F11` | naar de laatste lijst, nogmaals: naar het einde |
| `R` of spatiebalk | bericht markeren om te lezen |
| `E` | bericht markeren om te verwijderen |
| `Enter` | commando’s voor de markeringen verzenden |
| `Ctrl` en `Pijl omhoog`, `Pijl omlaag` | lijst ervoor of erna |

## Tekst bewerken {#edit}

| Toets | Werking |
|---|---|
| `Ctrl` en `C` | kopiëren |
| `Ctrl` en `X` | knippen |
| `Ctrl` en `V` | plakken |
| `Ctrl` en `A` | alles selecteren |

## In de dialoogvensters {#dialogs}

| Toets | Waar | Werking |
|---|---|---|
| `F1` tot `F12` | **Verbinden** | kiest het radiokanaal |
| `Ctrl` en `Pijl omhoog`, `Pijl omlaag` | lijst met apparaten | verplaatst het apparaat |
| `Insert`, `Delete` | lijst met stations | voegt een station toe of verwijdert het |
| `Enter` | gehoorde stations | opent **Verbinden** met het station |

::: since 4.0.4058
`F1` opent in de browser de pagina van de handleiding over het dialoogvenster of over de pagina die het toont, **Info › Handleiding** de
inhoudsopgave. In **Verbinden** en **Verzenden** kiest `F1` een kanaal, net als in het hoofdvenster.
:::

Onderstreepte letters zijn sneltoetsen: `Alt` en `B` opent het menu **Bestand**. Onder macOS bestaan ze niet.

::: since 4.0.4064
De kolommen van een lijst zijn aan hun kop met de muis te verslepen; de lijn tussen twee koppen verandert de breedte. Paxon onthoudt
de volgorde.
:::

## Experimenten {#experiments}

**Extra › Instellingen › Geavanceerd › Experimenten** schakelt functies in die nog worden beproefd. Ze kunnen veranderen of weer verdwijnen.
Een experiment geldt voor de core en daarmee voor al zijn vensters.

Het dialoogvenster vermeldt wat elk experiment doet. Een grijs selectievakje betekent dat de verbonden core het experiment niet bevat; de
tekst eronder vermeldt op welke computer die draait. Wordt een experiment uitgeschakeld, dan verwijdert **Toepassen** ook wat ermee is
ingesteld.

## Mappen en bestanden {#files}

Instellingen en gegevens staan in één map:

| Systeem | Map |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

| Bestand of map | Inhoud |
|---|---|
| `paxon.toml` | roepnamen, apparaten, kanalen, teksten, mappen, experimenten |
| `client.toml` | uiterlijk, geluiden, meldingen, startscherm, zoeken naar nieuwe versies |
| `state.toml`, `client.state.toml` | opgeslagen verbindingen, vensterposities, laatst gebruikte invoer |
| `paxon.toml.bak` | instellingen vóór een omzetting of import |
| `paxon.toml.broken` | onleesbare instellingen; Paxon begint dan met de standaardwaarden |
| `paxon-cores.toml` | andere computers waarop deze Paxon werkt, met hun sleutels |
| `paxon-clients.toml`, `paxon-relay.key` | sleutels van de toegestane computers, sleutel voor de relay |
| `paxon-mailbox` | berichten en gebruikers van de [mailbox van PaxNet](page:paxnet-mailbox) |
| `paxon-paxnet.state` | verbindingen van PaxNet tussen einde en volgende start |
| `paxon-convers.toml` | wat bezoekers in de [convers](page:convers) hebben ingesteld: `/personal`, breedte, tekenset |
| `paxon-axudp-10093.state` | stations van de [AXUDP-gebruikerstoegang](page:axudp-users) met hun adressen; in plaats van 10093 de UDP-poort daarvan |
| `Database` | stationsdatabase |
| `Station Keys` | openbare PGP-sleutels van de stations |
| `Sound` | geluiden |
| `Text Buffers` | tekst van de uitvoervensters en inhoud van de invoervakken |
| `Incomplete Files` | onvolledige bestanden om te hervatten |
| `Backups` | toestand vóór het terugzetten van een [reservekopie](page:backup) |
| `paxon.log`, `paxon-core.log` | logbestanden, met de extensie `.old` het vorige |

Ontvangen bestanden staan in de [ontvangstmap](page:receive-files#folder). Sluit Paxon af voordat je bestanden met de hand wijzigt.

::: warning
De map bevat wachtwoorden en sleutels in leesbare vorm. Geef voor foutmeldingen alleen het
[diagnosepakket](page:backup#diagnosis) door.
:::

## Opdrachtregel {#command-line}

Opties van `paxon`:

| Optie | Werking |
|---|---|
| `--config test.toml` | gebruikt dit instellingenbestand, bijvoorbeeld voor een tweede roepnaam |
| `--lang EN` | start in deze taal: `DE`, `EN`, `FR`, `ES`, `IT`, `PT` of `NL` |
| `--import-registry` | importeert de instellingen van [Paxon 3](page:from-paxon3) opnieuw |
| `--import-reg old.reg` | importeert ze uit een export van de Register-editor |
| `--version` | geeft de versie |

Bij elk instellingenbestand horen eigen begeleidende bestanden, bij `test.toml` dus `test.client.toml`, `test.state.toml` en
`test.client.state.toml`. Met verschillende instellingenbestanden in aparte mappen kan Paxon meer dan één keer draaien. Onder macOS staat
het programma in `Paxon.app/Contents/MacOS`.

## Paxon zonder venster {#core}

`paxon-core` bedient apparaten en verbindingen en wordt normaal door het venster gestart. Rechtstreeks aanroepen is bedoeld voor computers
zonder grafische omgeving:

| Optie | Werking |
|---|---|
| `--config BESTAND` | gebruikt dit instellingenbestand |
| `--listen ADRES` | neemt op dit adres verbindingen aan van vensters op andere computers, standaard poort 7040 |
| `--foreground` | geeft het logbestand ook in de terminal weer |
| `--install-service`, `--uninstall-service` | installeert of verwijdert de core als dienst |
| `--service-status` | toont de status van de dienst |
| `--system`, `--user` | kiest de systeemdienst of die van de gebruiker |
| `--take-data BESTAND` | geeft de gegevens van deze instellingen aan de systeemdienst |
| `--replace-data` | vervangt gegevens die de dienst al heeft; ze blijven in de submap `before <datum>` |
| `--setup-paxnet` | stelt PaxNet in met vragen in de terminal |
| `--edit` | opent de instellingen in een editor en controleert ze vóór het overnemen |
| `--check` | controleert de instellingen zonder wijziging |
| `--list-devices` | toont seriële poorten, modems en geluidskaarten |
| `--status` | toont de status van de draaiende core; met `--json` machineleesbaar |
| `--node ROEPNAAM` | opent de prompt van PaxNet als sysop |
| `--add-client NAAM` | maakt een sleutel voor een andere computer; met `--qr` ook als QR-code |
| `--remove-client NAAM`, `--clients` | trekt een sleutel in, toont ze alle |
| `--relay URL` | stelt de relay in waarlangs de core bereikbaar is; `off` schakelt hem uit |
| `--backup BESTAND` | maakt een reservekopie; met `--with-texts` inclusief de teksten, met `--with-keys` de wachtwoorden en sleutels |
| `--restore BESTAND` | zet een reservekopie terug; met `--with-keys` ook de sleutels voor andere computers en de relay, alleen als deze computer de gekopieerde vervangt |
| `--diagnosis BESTAND` | schrijft een diagnosepakket |
| `--install-update VERSIE` | installeert onder Linux deze versie of met `latest` de nieuwste |
| `--version`, `--help` | geeft versie of hulp |

::: since 4.0.4069
`--without-mail` laat bij `--backup` de berichten van de mailbox van PaxNet weg en bij `--restore` de aanwezige ongewijzigd.
:::

::: since 4.0.4060
`--setup-core` vraagt naar de toegang voor andere computers, in het lokale netwerk of via een relay, en stelt de dienst in, zie
[Server en Raspberry Pi](page:server#service). Het bewerkt dezelfde instellingen als `--setup-paxnet`.
:::

::: since 4.0.4061
`--self-update` installeert de nieuwste versie via de draaiende core, zonder beheerdersrechten als die de dienst van het systeem is, zie
[Bijwerken](page:server#update). Draait er geen core, dan vervangt het zelf een AppImage of de macOS-app, start het onder Windows het
installatieprogramma en vereist het `sudo` bij de Linux-pakketten. Een ZIP of `tar.gz` werkt het niet bij.
:::

::: since 4.0.4066
`--check --ports` controleert de apparaten van de draaiende core zonder te zenden en noemt per punt de oplossing, zie
[Controleren](page:devices#check). De uitvoer is Engels; de exitcodes zijn die van `--status`: 0 zonder fout, 1 met fout, 2 zonder draaiende
core.
:::

::: since 4.0.4071
`paxon-core --api` en `--mcp` verbinden scripts en AI-agenten met de draaiende core, `--files MAP` geeft hun een map voor bestanden vrij,
`--access BESTAND` leidt met de toegangsregel in dat bestand naar de core van een andere computer, zie
[Scripts en AI-agenten](page:scripts).
:::

`--status` en `--node` nemen de draaiende core van de gebruiker, anders die van de systeemdienst, en starten er geen. `--setup-paxnet` en
`--edit` bewerken de instellingen van de systeemdienst (macOS: van de gebruiker), alle andere zonder `--system` die van de gebruiker.
`--listen` geldt voor deze keer in plaats van `listen` in het instellingenbestand, samen met `--install-service` blijvend.
`--install-service --system` start een dienst die al draait opnieuw.

De Linux-pakketten bevatten een man-pagina: `man paxon-core`.

Het instellen van een computer zonder grafische omgeving wordt beschreven onder [Server en Raspberry Pi](page:server) en
[PaxNet zonder desktop](page:paxnet-headless).
