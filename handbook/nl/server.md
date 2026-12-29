Op een computer zonder grafische omgeving is de core genoeg. Je bedient hem met het venster van een andere computer. Deze pagina beschrijft
het instellen onder Linux, bijvoorbeeld op een Raspberry Pi bij de transceiver.

## Vereisten {#needs}

- Linux met systemd, 64 bit (`amd64`, `arm64`) of 32 bit (`i386`, `armhf`).
- Debian vanaf 12 (`armhf` vanaf 13), Raspberry Pi OS vanaf «bookworm» (32 bit vanaf «trixie»), Ubuntu vanaf 22.04 of een andere
  distributie met glibc vanaf 2.35.
- Toegang via SSH of console met beheerdersrechten.
- Paxon met venster op een tweede computer.

## Pakket installeren {#install}

Download het pakket `paxon-core` van de [releasepagina](https://github.com/udvlp/Paxon-NT/releases/latest). De architectuur vraag je op met
`dpkg --print-architecture`; Raspberry Pi OS met 64 bit is `arm64`.

| Systeem | Commando |
|---|---|
| Debian, Ubuntu, Raspberry Pi OS | `sudo apt install ./paxon-core_<versie>_arm64.deb` |
| Fedora | `sudo dnf install ./paxon-core-<versie>-1.x86_64.rpm` |
| Arch Linux, Manjaro | `sudo pacman -U paxon-core-<versie>-1-x86_64.pkg.tar.zst` |

Het pakket maakt het account `paxon` en de gegevensmap `/var/lib/paxon` aan. De dienst is daarna nog niet ingeschakeld.

## Dienst inschakelen {#service}

::: since 4.0.4060
De korte weg vraagt naar de toegang voor andere computers en schakelt de dienst in:

```
sudo paxon-core --setup-core
```

Beantwoord de vraag naar de toegang met `l` voor het lokale netwerk, `r` voor de relay of `b` voor beide. Aan het eind verschijnen de sleutel,
de toegangsregel, de QR-code en het adres voor de laptop; ga daar verder met [Andere computer toevoegen](page:lan#laptop). Open bij een actieve
firewall de genoemde poort, zie [Toegang uit het lokale netwerk](page:server#network). Nog eens aanroepen wijzigt de toegang. Apparaten en PaxNet blijven
zoals ze zijn.

De afzonderlijke stappen met de hand:
:::

```
sudo paxon-core --install-service --system
sudo paxon-core --status
```

De core draait meteen en na elke systeemstart. Je account wordt opgenomen in de groep `paxon`; nadat je je opnieuw hebt aangemeld, is voor
`--status` geen `sudo` meer nodig.

## Toegang uit het lokale netwerk {#network}

1. Open de instellingen met `sudo paxon-core --edit` en vul adres en poort in:

    ```toml
    [general]
    listen = "0.0.0.0:7040"
    ```

    `0.0.0.0` staat voor alle netwerken van de computer, een afzonderlijk adres alleen voor het netwerk daarvan. Zonder poort geldt 7040,
    zonder `listen` is alleen deze computer toegestaan. Een wijziging van de regel neemt de draaiende core ook zonder herstart over. Na het
    opslaan controleert `--edit` het bestand en start de dienst opnieuw.

2. Open de poort als er een firewall actief is: `sudo ufw allow 7040/tcp`.

3. Sta de laptop toe:

    ```
    sudo paxon-core --system --add-client laptop --qr
    ```

De uitvoer bevat de sleutel, de toegangsregel en de QR-code. Op de laptop volgt [Andere computer toevoegen](page:lan#laptop) met het adres
van de server.

## Toegang via de relay {#relay}

```
sudo paxon-core --system --relay wss://relay.paxon.app
sudo paxon-core --system --add-client laptop --qr
```

`listen` en port forwarding zijn daarvoor niet nodig. Het eerste commando toont de relay-ID; voer het vóór `--add-client` uit, zodat de
toegangsregel de relay bevat. `--relay off` schakelt hem uit. Zie over privacy [Via de relay](page:relay#privacy).

## Servers voor andere programma’s {#programs}

De [KISS- en AGWPE-server](page:other-programs) schakel je zonder venster in het instellingenbestand in:

```toml
[programs.kiss]
on = true
port = 8001
network = true
allowed = ["192.168.1.20"]
```

`[programs.agwpe]` heeft dezelfde sleutels, standaard is poort 8000. `network` stelt de server open voor andere computers, `allowed` beperkt
hem tot adressen of netwerken, `radio` tot één radiokanaal met de naam uit `--check`, en `sent = true` geeft de programma’s ook verzonden
frames. `--status` toont de status van de servers.

## Toegang beheren {#clients}

| Commando | Werking |
|---|---|
| `sudo paxon-core --system --clients` | toont naam, datum van toestaan en laatste verbinding |
| `sudo paxon-core --system --remove-client laptop` | blokkeert de sleutel |
| `sudo paxon-core --system --add-client laptop` | maakt een nieuwe sleutel, de oude wordt ongeldig |

`--system` slaat op de instellingen van de dienst. Zonder deze optie gelden de commando’s voor de instellingen van de aangemelde gebruiker.

## Apparaten instellen {#devices}

Roepnamen en apparaten stel je vanaf de laptop in onder **Extra › Instellingen**. Poorten, modems en geluidskaarten van de server toont
`paxon-core --list-devices`.

Het account `paxon` hoort bij de groepen `dialout` (Arch Linux: `uucp`), `audio` en `plugdev`. Verlangt een poort een andere groep, noem die
dan in `sudo usermod -aG <groep> paxon` en start de dienst opnieuw.

## Reservekopie {#backup}

```
sudo paxon-core --system --backup /root/paxon.zip --with-keys
```

`--with-keys` neemt wachtwoorden en sleutels versleuteld op en vraagt om een wachtwoord. Voor het terugzetten wordt de dienst stilgezet.
Daar slaat `--with-keys` alleen op de sleutels voor andere computers en de relay; laat het weg als de computer de gekopieerde niet vervangt:

```
sudo systemctl stop paxon-core
sudo paxon-core --system --restore /root/paxon.zip --with-keys
sudo systemctl start paxon-core
```

## Bijwerken {#update}

```
sudo paxon-core --install-update latest
```

Het commando downloadt de pakketten van de nieuwste versie, controleert en installeert ze en start de dienst opnieuw. Je kunt ook
[de andere kant vanaf de laptop bijwerken](page:manage-access#update). Vanzelf werkt de dienst zich niet bij. Wordt het pakket verwijderd,
dan stopt hij.

::: since 4.0.4061
`paxon-core --self-update` laat de draaiende dienst dezelfde update uitvoeren en wacht tot hij in de nieuwe versie draait. Dat kan zonder
`sudo`; het is genoeg dat je account tot de groep `paxon` behoort.
:::

## Logbestand en status {#log}

| Commando | Uitvoer |
|---|---|
| `paxon-core --status` | status van de apparaten, met `--json` machineleesbaar; exitcode 0 als alles foutloos draait, 1 bij een storing, 2 zonder draaiende core |
| `journalctl -u paxon-core -f` | doorlopend logbestand |
| `sudo paxon-core --check --system` | controle van de instellingen zonder wijziging |
| `sudo paxon-core --system --diagnosis problem.zip` | diagnosepakket zonder wachtwoorden |

Alle opties staan in het [naslagdeel](page:reference#core).

## Andere systemen {#other-systems}

| Systeem | Instellen |
|---|---|
| Linux zonder pakket | `paxon-core` uit de `tar.gz`; AppImage, alleen als dienst van de gebruiker: `./Paxon-<versie>-x86_64.AppImage --core --install-service --user` |
| Linux zonder systemd | `paxon-core --service --config <bestand>` door het init-systeem; een [voorbeeld voor OpenRC](https://github.com/udvlp/Paxon-NT/blob/main/packaging/linux/paxon-core.openrc) zit bij de broncode |
| macOS | `/Applications/Paxon.app/Contents/MacOS/paxon-core --install-service` |
| Windows | optie «Paxon Core als dienst installeren» in het installatieprogramma (onbemand: `/S /SERVICE`); die maakt ook de firewallregel voor particuliere netwerken en domeinnetwerken aan |

## Problemen oplossen {#trouble}

`the core does not start without its settings`
:   `paxon.toml` is niet leesbaar. De regel ervoor noemt de plaats. Verbeter die met `sudo paxon-core --edit`; de dienst probeert zelf
    opnieuw te starten.

`Permission denied` bij `paxon.toml`
:   `sudo chown paxon:paxon /var/lib/paxon/paxon.toml`

De laptop bereikt de server niet
:   Het logbestand bevat na de start «listens for other computers on 0.0.0.0:7040». Ontbreekt de regel, dan is `listen` niet gezet of de
    poort bezet. Anders houdt een firewall de verbinding tegen.

De laptop meldt een onbekende sleutel
:   De toegang is zonder `--system` gegeven en geldt dus niet voor de dienst.
