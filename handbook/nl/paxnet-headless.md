Zonder grafische omgeving draait PaxNet in het programma `paxon-core` als dienst. Pakket, dienst en toegang vanaf de laptop beschrijft
[Server en Raspberry Pi](page:server); deze pagina behandelt de node.

## Instellen met vragen {#setup}

```
sudo paxon-core --setup-paxnet
```

Het commando vraagt in het Duits of Engels naar roepnaam en SSID’s, poorten, buren, teksten, sysop-wachtwoord en de toegang voor andere
computers. Enter neemt de standaardwaarde tussen haakjes over. Pas aan het eind wordt er geschreven en start de dienst opnieuw. Nog een keer
aanroepen wijzigt de bestaande instellingen.

Je kunt de node ook vanaf de laptop instellen onder **Extra › PaxNet**.

## Instellingenbestand {#file}

```
sudo paxon-core --edit
```

opent `/var/lib/paxon/paxon.toml` en controleert het bestand vóór het overnemen. PaxNet is daarin een apparaat met `type = "node"`:

```toml
[[devices]]
type = "axudp"
host = "db0abc.example.org"
name = "DB0ABC"

[[devices]]
type = "node"
call = "DB0XYZ"
ssid_high = 3
greeting = "Digipeater Voorbeeldberg"
port_numbers = ["1 AXUDP10093 DB0ABC"]
links = ["1 DB0ABC"]
```

- `port_numbers` koppelt nummers aan de namen van de poorten. De namen geeft `paxon-core --check --system`: eerst de apparaten invullen,
  dan controleren, dan de namen overnemen.
- Seriële poorten horen met hun vaste naam uit `/dev/serial/by-id` in het bestand; `paxon-core --list-devices` toont ze.
- De core schrijft het bestand opnieuw. Commentaar gaat daarbij verloren.

Alle sleutels en voorbeelden voor AXUDP, KISS en twee radiokanalen met mailbox bevat de
[handleiding bij de broncode](https://github.com/udvlp/Paxon-NT/blob/main/PAXNET.md). Die zit ook in het pakket.

## Rechten en poorten {#rights}

| Apparaat | Nodig |
|---|---|
| AXUDP | UDP-poort in de firewall, bijvoorbeeld `sudo ufw allow 10093/udp`; achter NAT port forwarding |
| AXIP | `CAP_NET_RAW` |
| IPKISS | `CAP_NET_BIND_SERVICE` voor UDP-poort 93, met AXIP `CAP_NET_RAW` |

De dienst krijgt rechten met `sudo systemctl edit paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Daarna start je hem opnieuw met `sudo systemctl restart paxon-core.service`.

## Status {#status}

```
sudo paxon-core --status
```

noemt poorten, buren, aantal doelen en verbonden stations. De exitcode is 0 als alles foutloos draait; met `--json` is de uitvoer geschikt
voor bewaking.

## Prompt in de terminal {#node}

```
sudo paxon-core --node DL1ABC
```

verbindt je onder je roepnaam met de node, zonder wachtwoord als [sysop](page:paxnet-sysop#commands). `QUIT` of Ctrl+D beëindigt de
verbinding. Leden van de groep `paxon` hebben voor beide commando’s geen `sudo` nodig.

## Problemen oplossen {#trouble}

`paxon-core --check --system` meldt typefouten, onleesbare regels, onbekende poorten en ontbrekende rechten
:   De exitcode is 0 als er niets op te merken is.

De node start niet
:   `journalctl -u paxon-core -n 50` toont de oorzaak, meestal een poort waarvan het apparaat ontbreekt, of een fout in het bestand.
