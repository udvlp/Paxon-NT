Without a graphical desktop PaxNet runs in the program `paxon-core` as a service. Package, service and access from the laptop are described in
[Server and Raspberry Pi](page:server); this page covers the node.

## Setting up by questions {#setup}

```
sudo paxon-core --setup-paxnet
```

The command asks in German or English for callsign and SSIDs, ports, neighbours, texts, sysop password and access for other computers. Enter
takes the default in brackets. Only at the end are the settings written and the service restarted. Running it again changes the existing
settings.

Alternatively set up the node from the laptop under **Tools › PaxNet**.

## Settings file {#file}

```
sudo paxon-core --edit
```

opens `/var/lib/paxon/paxon.toml` and checks the file before applying it. PaxNet is a device in it, with `type = "node"`:

```toml
[[devices]]
type = "axudp"
host = "db0abc.example.org"
name = "DB0ABC"

[[devices]]
type = "node"
call = "DB0XYZ"
ssid_high = 3
greeting = "Digipeater Example Hill"
port_numbers = ["1 AXUDP10093 DB0ABC"]
links = ["1 DB0ABC"]
```

- `port_numbers` assigns numbers to the names of the ports. `paxon-core --check --system` prints the names: enter the devices first, then
  check, then copy the names.
- Enter serial ports with their permanent names from `/dev/serial/by-id`; `paxon-core --list-devices` lists them.
- The core rewrites the file. Comments are lost.

All keys and examples for AXUDP, KISS and two radio channels with a mailbox are in the
[guide in the source tree](https://github.com/udvlp/Paxon-NT/blob/main/PAXNET.md). The package contains it as well.

## Rights and ports {#rights}

| Device | Required |
|---|---|
| AXUDP | UDP port in the firewall, for example `sudo ufw allow 10093/udp`; behind NAT port forwarding |
| AXIP | `CAP_NET_RAW` |
| IPKISS | `CAP_NET_BIND_SERVICE` for UDP port 93, with AXIP `CAP_NET_RAW` |

The service gets rights with `sudo systemctl edit paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Then restart it with `sudo systemctl restart paxon-core.service`.

## State {#status}

```
sudo paxon-core --status
```

lists ports, neighbours, number of destinations and connected stations. The exit code is 0 when everything works; with `--json` the output
is suitable for monitoring.

## Prompt in the terminal {#node}

```
sudo paxon-core --node DL1ABC
```

connects you to the node under your callsign, as [sysop](page:paxnet-sysop#commands) without a password. `QUIT` or Ctrl+D ends the connection.
Members of the group `paxon` need no `sudo` for both commands.

## Troubleshooting {#trouble}

`paxon-core --check --system` reports typing errors, unreadable lines, unknown ports and missing rights
:   The exit code is 0 if there is nothing to report.

The node does not start
:   `journalctl -u paxon-core -n 50` shows the cause, usually a port whose device is missing, or an error in the file.
