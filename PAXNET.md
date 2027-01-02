# PaxNet on a computer without a desktop

A guide from the package to the running node, for a Raspberry Pi or a server with Linux and
systemd. Only the core is needed, the package `paxon-core`; everything is set in one file.
[Deutsch](PAXNET.de.md)

1. [Install](#1-install)
2. [Write the settings](#2-write-the-settings)
3. [Check them](#3-check-them)
4. [Switch the service on](#4-switch-the-service-on)
5. [Test](#5-test)
6. [Change something later](#6-change-something-later)
7. [A window on another computer](#7-a-window-on-another-computer)
8. [Backup and update](#8-backup-and-update)
9. [Keys of the settings file](#9-keys-of-the-settings-file)
10. [When something does not work](#10-when-something-does-not-work)

## 1. Install

Take the package `paxon-core` for your system from the
[releases](https://github.com/udvlp/Paxon-NT/releases/latest); `paxon`, the window, is not
needed. `dpkg --print-architecture` names the architecture: `arm64` for a 64-bit Raspberry Pi
OS, `armhf` for the 32-bit one (from Debian 13 on), `amd64` for a PC.

| System | Command |
|---|---|
| Debian, Ubuntu, Raspberry Pi OS | `sudo apt install ./paxon-core_<version>_arm64.deb` |
| Fedora | `sudo dnf install ./paxon-core-<version>-1.x86_64.rpm` |
| Arch Linux, Manjaro | `sudo pacman -U paxon-core-<version>-1-x86_64.pkg.tar.zst` |

The package makes the account `paxon` with the folder `/var/lib/paxon` and switches nothing on.

## 2. Write the settings

The short way asks for everything in the terminal: callsign, ports, neighbours, greeting, sysop,
and the access for a window on another computer.

```
sudo paxon-core --setup-paxnet
```

It writes the file, switches the service on and shows how it does; go on with
[step 5](#5-test) then. Called again, it proposes what is set, and leaves alone what it does not
ask for.

The other way is to write the file yourself. The service reads `/var/lib/paxon/paxon.toml`. Start from the example that is nearest to what
you want; they are in `/usr/share/doc/paxon-core/examples`
([packaging/examples](packaging/examples) in the source):

| Example | What it is |
|---|---|
| `paxnet-axudp.toml` | one AXUDP link to another node, no radio |
| `paxnet-kiss.toml` | a KISS TNC on a radio channel and an AXUDP link |
| `paxnet-flexnet.toml` | two radio channels, a FlexNet neighbour, a mailbox |

```
sudo install -o paxon -g paxon -m 640 /usr/share/doc/paxon-core/examples/paxnet-kiss.toml /var/lib/paxon/paxon.toml
sudo nano /var/lib/paxon/paxon.toml
```

Each `[[devices]]` is a port, and PaxNet is a device too, `type = "node"`. What to look out for:

* **Serial ports by their names.** `sudo paxon-core --list-devices` prints the serial ports, AATiS
  modems and sound cards as the file names them. For a USB device it is the name in
  `/dev/serial/by-id`, which stays the same; `/dev/ttyUSB0` may be another TNC after a restart.
* **Numbers of the ports.** Users, neighbours and the sysop name a port by its number. Without
  `port_numbers` that is its place in the file, counted from 0. Set them, as the examples do, so
  that a device added later does not shift them.
* **Names of the ports.** `port_numbers`, `closed_ports` and the other lists of ports take a name
  like `KISS:/dev/ttyACM0:0` or `AXUDP10093 DB0ABC`. `paxon-core --check` prints it for every
  device: write the devices first, check, then copy the names.
* **Language.** `language = "en"` in `[general]` sets that of the texts the core writes itself.
  Without it the core takes the system's if that is English or German, else German.
* **AXUDP** needs its local UDP port open in the firewall (`sudo ufw allow 10093/udp`) and, behind
  a router, forwarded to this computer.
* **AXIP** needs the right to open raw sockets: `sudo systemctl edit paxon-core.service` with the
  lines

  ```
  [Service]
  CapabilityBoundingSet=CAP_NET_RAW
  AmbientCapabilities=CAP_NET_RAW
  ```

* **IPKISS** needs a right too: over AXUDP `CAP_NET_BIND_SERVICE` for its local UDP port 93 (any
  below 1024), over AXIP `CAP_NET_RAW`. Give it in the same way; several stand in one line, with
  spaces between them. The TNC must name this computer as its destination, and port 93 must be open
  in the firewall (`sudo ufw allow 93/udp`).

* **Comments are lost.** The core writes the file anew when it ends or a window or a sysop changes
  something. Keep a copy with your comments elsewhere.

## 3. Check them

```
sudo paxon-core --check --system
```

It prints the ports with their numbers and names, the calls of PaxNet, and what is wrong:
mistyped keys, lines that cannot be read, ports that do not exist, serial ports that are missing
or that the account `paxon` may not open. It changes and starts nothing. Its exit code is 0
without problems, else 1.

## 4. Switch the service on

```
sudo paxon-core --install-service --system
```

The core runs now and after every start of the computer. The user who runs this joins the group
`paxon`. `sudo paxon-core --uninstall-service --system` switches it off again; the settings stay.

## 5. Test

```
journalctl -u paxon-core -f
```

shows the ports and how they do, for example

```
port 1 (KISS:/dev/ttyACM0:0): kiss
port 2 (AXUDP10093 DB0ABC): axudp
PaxNet: DB0XYZ-0 to DB0XYZ-3, neighbours set: 1, no sysop password
Paxon NT <version> listens on 127.0.0.1:40123 (/var/lib/paxon/paxon.toml)
port 1 (KISS:/dev/ttyACM0:0): ready, /dev/ttyACM0, 9600
PaxNet: neighbour DB0ABC (FlexNet) on port 2 up
```

How it does at any time:

```
sudo paxon-core --status
```

shows the ports with their state, the neighbours of PaxNet, the destinations it knows and who is
connected.

```
sudo paxon-core --node DL1ABC
```

connects you to PaxNet in the terminal, with your callsign and as its sysop, without a password.
`HELP` lists the commands, `QUIT` or Ctrl+D ends it. Then connect over the air or from the
neighbour.

Members of the group `paxon` need no `sudo` for these two.

## 6. Change something later

```
sudo paxon-core --edit
```

opens a copy of the file in your editor (`editor`, `nano`, or the one `EDITOR` names) and looks it
over as `--check` does. Only when nothing is wrong, or you say so, it takes the place of the file and
the service starts anew with it. `sudo paxon-core --setup-paxnet` asks the questions of step 2 again.

A script writes the file itself, checks it and restarts the service:
`sudo paxon-core --check --system && sudo systemctl restart paxon-core`. Always check first: at the
restart the core writes the file anew, and a mistyped key is gone then.

PaxNet keeps its connections over a restart of up to 15 minutes.

Most settings of PaxNet change without a restart at its prompt: `sudo paxon-core --node DL1ABC`, `H`
lists the commands of the sysop. They are kept at once. Commands can come from a file or a script as
well, for example `echo "LINKS" | sudo paxon-core --node DL1ABC`.

A sysop does the same over the air: `SYSOP` asks for some characters of
`sysop_password`, `H` then lists the commands. What could shut the sysop out goes back after 10
minutes unless it is kept with `COMMIT` over a new connection; `ROLLBACK` takes
it back at once.

## 7. A window on another computer

Paxon on a PC shows this core with all its dialogs, Tools › PaxNet and View › PaxNet Status among
them. If you did not set the access up in step 2, this asks for it alone, in the same network or from
outside over a relay, and leaves devices and PaxNet as they are:

```
sudo paxon-core --setup-core
```

The access line it prints goes into the core switcher of the window, Add another computer, with the
address it names. In the same network, open TCP port 7040 in the firewall; a relay needs no open port.

By hand it is `listen = "0.0.0.0:7040"` in `[general]` for the same network, or
`sudo paxon-core --system --relay wss://relay.paxon.app` for the relay, and then a key for the PC:
`sudo paxon-core --system --add-client laptop --qr`.
`--clients` lists the keys, `--remove-client laptop` takes one back.

## 8. Backup and update

```
sudo paxon-core --system --backup /root/paxnet.zip --with-keys
```

puts the settings into one file; `--with-keys` adds the passwords and keys, encrypted with a
password it asks for. To put it back:

```
sudo systemctl stop paxon-core
sudo paxon-core --system --restore /root/paxnet.zip --with-keys
sudo systemctl start paxon-core
```

An update is the new package, installed as in step 1, or

```
sudo paxon-core --install-update latest
```

which asks GitHub for the newest release, downloads its packages, checks them and installs them if
they are newer. A version in place of `latest` takes that one. The service restarts by itself.

```
paxon-core --self-update
```

has the running service do the same, without `sudo`: it is enough to be a member of the group `paxon`,
as whoever set the service up is after logging in again. It waits until the service runs in the new
version. Nothing is updated without being asked.

## 9. Keys of the settings file

Every key may be left out; its default then applies. Times of a TNC are in steps of 10 ms.

### Every device

| Key | Meaning |
|---|---|
| `type` | what it is: one of the headings below |
| `disabled` | `true` switches the device off; default `false` |
| `lent` | `true` lends the radio port to a Paxon on another computer (`paxon` below): it then belongs to that one alone; needs `lend_ports = true` ([Experiments](#experiments)); not for `hostmode_serial`, `flexnet`, `node` and `paxon`; default `false` |

### `node`

PaxNet itself, once per file. "Names of ports" are those `--check` prints; for AXUDP the first word
alone (`AXUDP10093`) means all devices on that UDP port.

| Key | Meaning |
|---|---|
| `call` | callsign without SSID; needed |
| `ssid_low`, `ssid_high` | first and last SSID PaxNet answers, 0 to 15; default 0 and 0. It names itself with the first |
| `greeting` | text after "PaxNet" and the version |
| `info`, `news` | answers to `INFO` and `AKTUELL` |
| `help` | answer to `HELP`; empty: the list of the commands |
| `commands` | own commands of the prompt that connect to a station, `"name [port:]call [digipeaters]"`: `"DX DB0ABC-6"`; `"M -8"` is SSID 8 of the node |
| `timeout` | minutes without traffic until a visitor is disconnected; default 0 = never |
| `connects` | connects of a station at a time, 0 = any number; default 16 |
| `port_numbers` | numbers of the ports, `"number name"`, up to 99: `"1 KISS:/dev/ttyACM0:0"` |
| `ports_off` | names of ports PaxNet does not work on |
| `link_ports` | radio channels of TNCs in hostmode and of FlexNet on which PaxNet gives access, by their ID, `"HM31"`; see [below](#hostmode-tncs-and-flexnet) |
| `closed_ports` | names of ports on which only nodes may connect |
| `only_ports` | names of ports that are for PaxNet alone, not for Paxon's own connections |
| `links` | neighbours, `"port call [digipeaters] [kind] [number] [sign]"`: see below |
| `horizon` | destinations this far away (1/10 s) or more are not reached, 16 to 5000; default 3000 |
| `find_ports` | names of ports on which FlexNet neighbours find each other |
| `alias` | alias in NET/ROM, up to 6 characters; empty: no NET/ROM |
| `netrom_ports` | names of ports on which NODES broadcasts are sent and taken |
| `nodes_minutes` | minutes between NODES broadcasts, 0 = none; default 60 |
| `search` | ways `FIND` calls on, `"port [digipeaters]"` |
| `blocked` | `"[port:]pattern [connects]"`, `*` and `?` in the pattern: `"DL1ABC"` blocks the station, `"2:DL* 3"` allows three connects each on port 2 |
| `convers` | partners of the convers, `"[port:]call [digipeaters]"` or `"host[:port]"` on the Internet (3600 without one) |
| `shared` | ports on one transmitter, `"port port [baud]"` (1200 without one): they take turns |
| `dama_ports` | names of ports on which PaxNet is DAMA master |
| `sysop_password` | 20 characters at least, else nobody gets in as sysop |
| `mailbox` | the mailbox of PaxNet, `{ on = true, ssid = 7 }`: see [below](#the-mailbox) |

A neighbour in `links` is `FLEXNET` (also without a kind), `NETROM` (the number is its quality),
`INP3`, or `LOCAL`, a station without a network of its own, such as a mailbox (the number is its
highest SSID). Instead of `LOCAL` FlexNet's signs at the end do as well: `"1 DB0MBX-8 $"`, or
`"1 DB0ABC-9 #"` for a station that only the sysop sees at the prompt (who knows its call still gets
there, and the neighbours are told of it). With `"1 DB0MBX-8 @"` PaxNet tests every three minutes
whether the station is there, with a SABM that UA or DM answers: callers need not wait for one that
is away, and `LINKS` shows the time it takes. For a FlexNet neighbour a sign at the end limits what is
told:

| Sign | Meaning |
|---|---|
| `-` | the neighbour itself is not told to others |
| `!` | its destinations are not told to others |
| `>` | neither is |
| `)` | neither is, and users do not see it |
| `+` | dearer by 2000: a way round only |
| `=` | its destinations are not told to others, and it is told nothing |
| `<` | it is told nothing: PaxNet only listens |

### The mailbox

PaxNet has a mailbox of its own, used as DieBox is: `MAIL` at the prompt leads into it. It is local,
nothing goes on to others; what visitors can do there is in the
[handbook](https://paxon.app/hb/en/paxnet-mailbox). Its settings are the keys of `mailbox`, or a
section `[devices.mailbox]` behind those of the device `node`:

```toml
[devices.mailbox]
on = true
ssid = 7
boards = ["ALL 90 Everything for everybody", "SYSOP 0 S From the sysop"]
```

| Key | Meaning |
|---|---|
| `on` | `true`: there is one; default `false` |
| `ssid` | an SSID of PaxNet, not the first, that leads straight into it; without it only `MAIL` does |
| `greeting`, `info` | text at the login, answer to `INFO` there |
| `boards` | `"name [days] [S] description"`: a message stays for so many days, 0 = for ever, default 90; with `S` only the sysop writes there |
| `read_days`, `unread_days` | days a personal message stays after it has been read, and one that has not been; 0 = for ever; default 30 and 180 |
| `max_size` | kB of a message, 1 to 1000; default 64 |
| `max_day` | messages a station may write in 24 hours, 0 = any number; default 50 |
| `max_total` | MB of all messages, 1 to 1000; default 50 |
| `hour` | hour from which on it is tidied up every day, 0 to 23; default 4 |

The messages are files in the folder `paxon-mailbox` beside the settings file. `--backup` takes them
along unless `--without-mail` is given, and `--status` counts them.

### Beacons

Each `[[beacons]]` is a text that PaxNet, or Paxon under a callsign of its own, sends again and
again. It stands beside the devices, not in one:

| Key | Meaning |
|---|---|
| `text` | the text, up to 256 characters, with variables: see below |
| `channel` | name of the port, as `paxon-core --check` prints it; `"*"`, as without it: all |
| `call` | callsign it is sent under; without it that of PaxNet: it rests while PaxNet does not run |
| `destination` | destination and digipeaters; default `"BEACON"` |
| `minutes` | how often, 1 to 1440; default 30 |
| `active` | `false`: switched off |
| `restart` | `false`: it is switched off when the core starts anew |

What is no variable in the text stays as it is:

| Variable | Meaning |
|---|---|
| `%T`, `%D` | time (`14:05`) and date (`2026-12-24`) of the computer |
| `%Z` | day and time in UTC, as APRS has them (`241305z`) |
| `%V`, `%U`, `%C` | version, how long the core has been running, the callsign of the beacon |
| `%M` | the callsigns mail waits for in the mailbox of PaxNet, else `none` |
| `%(name)` | the first line of the file `name` in the folder `Beacons` beside the settings file |
| `%%` | a percent sign |

So `text = "%C, %(weather.txt)"` sends what another program writes to `Beacons/weather.txt`
(on Linux `/var/lib/paxon/Beacons/weather.txt`, readable for the account `paxon`). While there is
no such file, or its first line is empty, this beacon is not sent. Names consist of letters,
digits, `-`, `_` and `.`; no other folder can be named. A beacon that is due soon (a tenth of its
interval, half a minute at most) goes along with the next transmission on its port and so needs
none of its own.

At the prompt the sysop has the beacons of PaxNet that are switched on, one a line, as `minutes
port destination [digipeaters] :text` (port `*` = all). Up to Paxon NT 4.0.4056 the settings had
them so, too, in the key `beacons` of the device `node`; the core takes those lines over at its
next start.

### Other programs

Programs such as those for APRS can use the ports of the core over TCP, beside PaxNet: over KISS
(`[programs.kiss]`) or as at the AGW Packet Engine (`[programs.agwpe]`), there with connections
under callsigns of their own, too. Those of the core and of PaxNet stay with them: a connect to one
of them never goes to a program. Each of the two sections has these keys:

| Key | Meaning |
|---|---|
| `on` | `true`: the server runs; default `false` |
| `port` | TCP port; default 8001 for KISS, 8000 for AGWPE |
| `network` | `true`: programs on other computers reach it too; default `false`. There is no password: whoever reaches the port can send |
| `allowed` | with `network`: only programs at these IPv4 addresses or in these networks, such as `["192.168.1.20", "192.168.2.0/24"]`; without it all. This computer itself always |
| `radio` | name of the one port it offers, as `paxon-core --check` prints it, or the ID of the radio port of a hostmode TNC or of FlexNet; without it all, numbered in the order of the devices, for KISS from 0, for AGWPE from 1, those of hostmode TNCs and FlexNet last |
| `sent` | `true`: the programs also get what the core and other programs send; default `false` |

`--status` names the programs connected and their connections. Hostmode TNCs and FlexNet do layer 2
themselves: of the frames a program builds itself, only UI frames with text go out over them.

### Experiments

The section `[experiments]` switches on what is still on trial and may change or be removed again:

| Key | Meaning |
|---|---|
| `lend_ports` | `true`: ports are lent (`lent`) and those of another Paxon used (`paxon`); default `false`. Without it the core passes over both and names them in the log and with `--check`; the next change of the settings removes them from the file |

### `axudp`

| Key | Meaning |
|---|---|
| `host` | name or IPv4 address of the other station; needed |
| `remote_port`, `local_port` | its UDP port and the own one; default 10093 |
| `name` | short name, part of the port's name |
| `keepalive` | seconds until an empty datagram keeps the way through a router open, 0 = never; default 25 |
| `parameters` | layer 2 parameters |

### `axudp_users`

The user access: stations from any address, without entering them. PaxNet remembers for each callsign
where it last sent from, over a restart too. Devices `axudp` on the same UDP port keep their stations;
there is one user access per UDP port. Callsigns are not verified there unless `login` is on: then a
station gets to the prompt only until it has logged in with `LOGIN`.

| Key | Meaning |
|---|---|
| `local_port` | own UDP port, to which the users send; default 10093 |
| `direct` | `true`: frames for the callsign of another user also go to them directly; default `false`: the users hear only PaxNet |
| `login` | `true`: users log in with `LOGIN` at the prompt; before that no connects onwards, no digipeating, no convers, no mailbox; default `false` |
| `users` | those who can log in, one entry each: callsign without SSID and a password of at least 20 characters, e.g. `["DL1ABC k7m2x9…"]` |
| `name` | short name, part of the port's name; without it that is `AXUDP10093 users` |
| `parameters` | layer 2 parameters |

### `axip`

| Key | Meaning |
|---|---|
| `host` | name or IPv4 address of the other station; needed |
| `name` | short name |
| `keepalive` | as with `axudp`; default 0 |
| `parameters` | layer 2 parameters |

### `ipkiss`

A TNC4e on the network, one device for each of its radio ports.

| Key | Meaning |
|---|---|
| `host` | name or IPv4 address of the radio port; needed |
| `name` | short name |
| `axip` | AXIP instead of AXUDP, as `ipkiss` was started on the TNC; default `false` |
| `remote_port`, `local_port` | UDP port of the TNC and the own one, to which it sends (AXUDP); default 93 |
| `crc` | the TNC sends checksums; `false` for `ipkiss -c`; default `true` |
| `tx_delay`, `persistence`, `slot_time`, `tx_tail`, `full_duplex` | as with `kiss`; default 25, 63, 10, 3, `false` |
| `parameters` | layer 2 parameters |

### `sixpack`, `kiss`, `srp`

If there is 6PACK firmware for the TNC, take `sixpack` rather than `kiss`: the TNC then reports DCD
and transmit state in real time, and the core notices whether it answers.

| Key | Meaning |
|---|---|
| `port` | serial port; needed |
| `name` | short name |
| `baudrate` | between computer and TNC; default 9600 |
| `rts_cts` | hardware handshake; default `false` |
| `kiss_port` | port of a TNC with several, 0 to 15 (6PACK: the TNC in the ring, SRP: the port of the ring); default 0 |
| `tx_delay` | from keying to the data; default 25, `--setup-paxnet` suggests 15 for 6PACK |
| `persistence` | chance of sending on a free channel, 0 to 255; default 63 |
| `slot_time` | wait between looks at the channel; default 10 |
| `tx_tail` | hold of the transmitter after the data; default 3 |
| `full_duplex` | send without waiting for a free channel; default `false` |
| `send_params` | send these values to the TNC (KISS); default `true` |
| `kiss_checksum` | `"none"`, `"smack"` or `"rmnc"`; default `"none"` |
| `kiss_ack` | the TNC reports when each frame has been sent (ACKMODE); not together with a checksum; default `false` |
| `kiss_init` | lines that switch the TNC into KISS, `^` for control characters; empty: it is in KISS |
| `kiss_leave` | leave KISS at the end; default `false` |
| `kiss_exit` | lines for the TNC after that |
| `parameters` | layer 2 parameters |

### `direwolf`

| Key | Meaning |
|---|---|
| `host`, `port` | computer and KISS TCP port; default `"localhost"` and 8001 |
| `name` | short name |
| `kiss_port` | radio channel of Direwolf; default 0 |
| `send_params` | send the times below, instead of Direwolf's own; default `false` |
| `tx_delay`, `persistence`, `slot_time`, `tx_tail`, `full_duplex` | as with `kiss`; default 30, 63, 10, 10, `false` |
| `start` | start Direwolf if it does not run; default `false` |
| `program`, `config_file` | what is started then; default `"direwolf"` and its own configuration |
| `parameters` | layer 2 parameters |

### `agwpe`

| Key | Meaning |
|---|---|
| `host`, `port` | computer and TCP port of the server; default `"localhost"` and 8000 |
| `name` | short name |
| `radio_port` | radio port of the server, from 1; default 1 |
| `user`, `password` | login, if the server asks for one |
| `parameters` | layer 2 parameters |

### `paxon`

The radio port that a Paxon on another computer lends (`lent = true` there); `lend_ports = true`
is needed on both ([Experiments](#experiments)):

| Key | Meaning |
|---|---|
| `access` | access line of the other Paxon (`paxon-core --add-client NAME` there); it contains the key |
| `address` | its address, `"192.0.2.34"` or `"shack:7040"`; needed if the access line was made without a relay, and goes before the one in it |
| `port` | the port there, as `paxon-core --check` names it, for example `"KISS:COM3:0"` |
| `name` | short name |
| `parameters` | layer 2 parameters |

### `soundmodem`

| Key | Meaning |
|---|---|
| `input`, `output` | recording and playing device as the system names them; empty: the default ones |
| `name` | short name |
| `input_channel`, `output_channel` | `"left"` or `"right"`; default left, and both for playing |
| `baudrate` | 1200 or 9600, for Robust Packet 200 (R300) or 600 (R600); default 1200 |
| `fec` | `"none"`, `"fx25"`, `"il2p"` or `"il2p_crc"`; default `"none"` |
| `ptt` | `"none"` (VOX), `"rts"`, `"dtr"` or `"cm108"`; default `"none"` |
| `ptt_port` | serial port or CM108 device for it |
| `gpio` | pin of the CM108, 1 to 8; default 3 |
| `civ` | keying over Icom's CI-V, `{ address = 164, own = 224, baudrate = 19200 }` |
| `level` | transmit level in percent; default 50 |
| `tx_delay`, `persistence`, `slot_time`, `tx_tail`, `full_duplex` | as with `kiss`; default 30, 63, 10, 3, `false` |
| `emphasis` | at 1200 bit/s: send 2200 Hz louder than 1200 Hz, in dB, -12 to 12; default 0 |
| `number` | tells soundmodems with one recording device apart; default 0 |
| `parameters` | layer 2 parameters |

### `aatis`

| Key | Meaning |
|---|---|
| `port` | the modem; empty: the first one found |
| `name` | short name |
| `baudrate` | mode: 1200, 4800, 9600, 9612 or 1296; default 9600 |
| `tx_delay`, `persistence`, `slot_time`, `full_duplex` | as with `kiss` |
| `parameters` | layer 2 parameters |

### `tnc7multi`

The TNC7multi with its switch at 1 (FlexNet).

| Key | Meaning |
|---|---|
| `port` | serial port; needed |
| `name` | short name |
| `baudrate` | between computer and TNC; default 460800 (USB with TOS 1.22; before 115200, on RS232 38400) |
| `rate` | on the air, 1200 to 115200; default 9600, more needs an additional modem |
| `modulation` | output voltage in mV peak to peak, 100 to 2200; default 1000 |
| `tx_filter` | transmit filter (TxFIR), 0 to 15; default 0 |
| `mute` | receiver mute after sending (RxMuteD) in ms, 0 to 255; default 0 |
| `tx_delay`, `persistence`, `slot_time` | as with `kiss`, `tx_delay` at most 51; default 15, 63, 10 |
| `full_duplex` | send without waiting for a free channel; default `false` |
| `parameters` | layer 2 parameters |

### `pr430`

| Key | Meaning |
|---|---|
| `port` | serial port; needed |
| `name` | short name |
| `frequency`, `shift` | in Hz; 0 leaves the frequency as it is |
| `mode` | 0 unchanged, 1 FSK 9600, 2 AFSK 1200; default 0 |
| `power` | 0 unchanged, 1 low, 2 medium, 3 high; default 0 |
| `tx_delay`, `persistence`, `slot_time` | as with `kiss`; default 6, 63, 10 |
| `parameters` | layer 2 parameters |

`parameters` has the layer 2 parameters of TheFirmware, one per line; leave it out unless you know
what you want to change.

### Hostmode TNCs and FlexNet

A TNC in hostmode (`hostmode_serial`) and FlexNet (`flexnet`) do their own layer 2. PaxNet uses them
for access only: stations connect to it there, and from the prompt they reach stations on the channel.
There are no neighbours (only `LOCAL`), no digipeating, no `FIND` and no `PING`. PaxNet works on the
channels named in `link_ports`:

| ID | Channel |
|---|---|
| `HM3` | TNC2 at `COM3`; `HM30` for a PTC-IIe |
| `HM31`, `HM32` | port 1 and 2 of a TNC3 or PTC at `COM3`; `HM31` for the packet port of an SCS DR-7x00 or DR-9400 |
| `HM/dev/ttyUSB01` | port 1 at `/dev/ttyUSB0` |
| `FLEX01` | channel 1 of FlexNet |

Each call of PaxNet takes a channel of a hostmode TNC, after those of Paxon: set `ssid_low` and
`ssid_high` to no more than the TNC has. Outwards PaxNet calls with the call of the user and the SSID
turned round (15 minus SSID). This has not been tried with a real TNC or FlexNet yet.

## 10. When something does not work

`sudo paxon-core --status` tells what does not work now, `journalctl -u paxon-core -n 50` what has
happened: the core names what is wrong with the settings at its start
and every port that does not work. A port's error is written once, not at every attempt.

`sudo paxon-core --check --ports` looks at the ports while the core runs, without sending: whether
the TNC answers, the level, a channel that never gets free, damaged frames, the stations heard and
the air time, each with what to do about it. The exit codes are those of `--status`.

| What you see | What it is |
|---|---|
| `the core does not start without its settings` | the file cannot be read; the line is named above. Mend it with `sudo paxon-core --edit`: the service tries again every 5 to 30 seconds and then starts by itself |
| `Permission denied` for `paxon.toml` | `sudo chown paxon:paxon /var/lib/paxon/paxon.toml` |
| `settings: ... no setting of this name` | a mistyped key; what it was to set has its default |
| `settings: ... cannot be read and is left out` | a line of PaxNet with a mistake in it; the others work |
| `port 1 (...): does not work: ...` | the TNC is not there or the port is taken; it is tried again and works once it is there |
| no right to open the serial port | the port's group is not one of the account's: `ls -l` on the port names it, `sudo usermod -aG <group> paxon` adds the account, then restart the service |
| the port is ready, nobody hears PaxNet | the baud rate between computer and TNC, the TNC not in KISS, `tx_delay` too short |
| IPKISS is ready, nothing is heard | it is ready without an answer of the TNC: its address, its destination, the firewall, `axip` and `crc` as `ipkiss` was started |
| AXUDP is ready, the neighbour stays away | the UDP port in the firewall or router, or the other side has not entered this computer |
| the neighbour does not come up | it needs PaxNet as its neighbour too, with the right call and protocol |
| nobody gets in as sysop | `sysop_password` has fewer than 20 characters |

A program that watches the computer takes the exit code of `paxon-core --status`: 0 all is well, 1 a
port, a server for other programs or PaxNet does not work, 2 no core runs, as Nagios has them. (A neighbour that is down is no
error.) `--status --json` prints everything for programs: `ok`, `ports` with their `state` (`ready`,
`starting`, `error`, `off`), `programs` (the servers for other programs), and `paxnet` with `neighbours`, `destinations` and `visitors`. Times are
in seconds, those of the links and the costs in tenths of a second. A file
`/etc/cron.d/paxnet` with this line mails when something is wrong:

```
*/10 * * * * root paxon-core --status --system > /run/paxnet.txt 2>&1 || cat /run/paxnet.txt
```

`sudo paxon-core --system --diagnosis problem.zip` collects the logs and the settings without
passwords for a [problem report](https://github.com/udvlp/Paxon-NT/issues); callsigns and
addresses are in it.
