The sysop changes the settings of the node at the prompt, over the air as well. The commands largely correspond to those of FlexNet.

## Password {#password}

Under **Tools › PaxNet** enter a **Sysop password** of at least 20 characters, preferably more than 40 random ones. A shorter one switches off
access from outside. It cannot be changed over the air.

## Login {#login}

```
=>sysop
DB0XYZ> 6 9 7 23 16
```

The numbers are positions in the password, counted from 1. The answer contains the characters at these positions in this order and without
spaces; any text may stand before and after them, on a line of 80 characters at most. On success the node answers `*** ok`, on
failure only the prompt appears. `MODE` shows whether the login is still valid.

Paxon answers the challenge by itself if a password of the type **Sysop** with the method `BayCom` is entered for the station, see
[Passwords](page:passwords).

After three wrong answers the station is locked on this port for 60 minutes. `*** not possible` means a lock or a missing password. The login
is valid until the end of the connection.

::: warning
Everything transmitted can be read by others. Each login reveals five characters of the password, and sender callsigns can be forged. After
the login everything on this connection counts as the sysop's: whoever transmits under the same callsign can slip in commands. Use a long
random password for this node only, and change it after many logins.
:::

## Operator at the computer {#local}

Over the channel »PaxNet« in the dialog **Connect** and with `paxon-core --node` you are sysop without a password. Changes take effect at once
here and need no confirmation.

## Commands {#commands}

| Command | Effect |
|---|---|
| `MY DB0XYZ 0 9` | callsign and SSID range |
| `L 2 DB0ABC` | enters a neighbour, line as on the page [Neighbours](page:paxnet-neighbours#add) |
| `L - 2 DB0ABC` | removes a neighbour |
| `MODE` | ports with properties and TX delay |
| `MODE 1 +mk` | sets all properties of port 1; what is not named is off |
| `P N 2 5` | port 5 gets number 2 |
| `P I 30` | minutes until idle users are disconnected, as `SET TIMEOUT` |
| `P T 25 1` | TX delay of port 1, in 10 ms |
| `SET ALIAS GIESS` | alias in NET/ROM |
| `SET HORIZON 3000` | horizon, likewise `NODES`, `CONNECTS`, `TIMEOUT` |
| `READ I` | prints a text or list |
| `WRITE I` | replaces a text or list |
| `KILL 12` | ends a connection, number from `USERS` |
| `RESET 2 DB0ABC` | restarts the link to the neighbour |
| `COMMIT` | keeps changes on trial (up to 4.0.4073 `OK`) |

After the login, `H` lists these commands too.

Characters for `MODE`: `+` PaxNet on for the port, `-` off, `a` find FlexNet neighbours, `m` DAMA master, `n` `NODES`, `k` nodes only, `p`
only for PaxNet.

::: since 4.0.4066
On channels with the property [access only](page:paxnet-ports#access) only `+` and `-` apply.
:::

After `P T` the port restarts; its connections end.

A port you are connected through restarts or goes only 10 seconds after the answer, so that it still reaches you, any other at once (up to
4.0.4074 every port that works after 20 seconds). If you come over NET/ROM, every port that works waits.

::: since 4.0.4060
| Command | Effect |
|---|---|
| `MONITOR` | shows the frames of all ports until an empty line |
| `MONITOR 1 DL*` | port 1 only and only callsigns that match the pattern; several ports are possible as well |

`TRACE` is the same. The node does not show the frames of your own connection, nor those of other sysops who are monitoring, at another node
on the frequency too, as each line would cause new frames. Over NET/ROM you do not see the links between nodes of NET/ROM. If the link does
not keep up, lines are left out: `*** 12 frames lost`.
:::

::: since 4.0.4065
| Command | Effect |
|---|---|
| `PING 1:DB0ABC` | five TEST frames to a station and the round trip of the answers in ms, until a line is entered; without a port the node chooses the way as with `CONNECT` |
| `CAL 2 5` | port 2 sends a test signal for setting the deviation for 5 minutes, without a number for one, 60 at most; `CAL 2 0` ends it |
| `TALK * Restart at 20:00` | sends a line to everybody at the prompt and in the convers |
| `STAT R` | resets the counters of `STAT` and `PARMS`; `STAT` then shows since when they have been running |
| `P P 63 1` | persistence of port 1, 0 to 255 |
| `P W 10 1` | slot time of port 1, in 10 ms |
| `RESET 2` | closes and reopens port 2, for example when the TNC hangs |
| `MODE` | also shows persistence, slot time and state: `ok`, `starting`, `down` with the time since the failure, or the time until the restart |

`CAL` is available for 6PACK, SRP, PR430 and the soundmodem, which sends `Mark` and `Space` in turn, see
[Calibrating](page:devices#calibrate). Connections on the port rest meanwhile, your own included.

What is said of `P T` applies to `P P` and `P W` too. `RESET 2` ends the connections of the port as well. If the port is your only way to
the node, a restart that fails shuts you out.
:::

::: since 4.0.4074
`P T`, `P P` and `P W` take effect at once and without a restart; the connections are kept. Only an AATiS modem and a TNC with IPKISS
restart.

| Command | Effect |
|---|---|
| `ATTACH 16 AXUDP 192.0.2.1 L1234 D2345 DB0ABC` | port 16 over AXUDP to this address: own UDP port 1234, 2345 there, name DB0ABC |
| `ATTACH 17 AXIP node.example.org` | port 17 over AXIP |
| `ATTACH 18 IPKISS 192.0.2.9` | port 18 over IPKISS to a TNC; followed by `AXIP`: straight over IP, by `NOCRC`: the TNC sends no checksum |
| `ATTACH 3 6PACK /dev/ttyUSB0 38400 K1 2m` | port 3 with a 6PACK TNC on this serial port: 38400 baud, TNC 1 in the ring, name 2m |
| `ATTACH 4 KISS COM3 9600` | port 4 with a KISS TNC |
| `ATTACH 5 DIREWOLF localhost` | port 5 over Direwolf on the same computer |
| `ATTACH` | the ports `ATTACH` can set up, each as a line to type |
| `ATTACH ?` | serial ports of the computer and the ports on them |
| `DETACH 16` | removes port 16 |

| Device | Options after the serial port or address |
|---|---|
| `6PACK`, `SRP` | baud rate, `K`: number of the TNC in the ring |
| `KISS` | baud rate, `K`: KISS port, `SMACK`, `RMNC` or `NOCRC`: checksum |
| `TNC7MULTI` | baud rate, `R`: speed on the channel |
| `PR430` | none |
| `AATIS` | instead of the serial port `AS296` or `AS607`, may be left out; baud rate on the channel |
| `DIREWOLF`, `AGWPE` | `D`: TCP port, `K`: radio channel |

The options and the name may be left out; the UDP ports are then 10093 with AXUDP and 93 with IPKISS. If the number is taken, the port gets
the new values and keeps those not named, its number and its neighbours. A new port works at once. One that is running restarts or goes; its
connections end. Over the air both commands are [on trial](page:paxnet-sysop#trial) first. After `DETACH` the neighbours stay entered for
the number; `L -` removes them.

On Linux the service needs [rights](page:paxnet-headless#rights) for AXIP and IPKISS, which are only given at the computer. Set them up before
the first `ATTACH`: without them the port is entered but does not work, and `MODE` shows `down`.

Another TNC in the same ring, or another KISS port of the same TNC, takes the baud rate and the other values from the first. TXDELAY,
persistence and slot time are set with `P T`, `P P` and `P W`. The soundmodem, hostmode TNCs, PACTOR modems, FlexNet and AXUDP for users are
set up at the computer.
:::

## Texts and lists {#texts}

| Letter | Content |
|---|---|
| `C` | greeting |
| `I`, `A`, `H` | answers to `INFO`, `AKTUELL`, `HELP` |
| `B` | beacons |
| `S` | search ways for `FIND` |
| `T` | channels on one transmitter |
| `V` | partners of the convers |
| `X` | block list |

::: since 4.0.4060
`M` stands for the node’s [own commands](page:paxnet-setup#commands). Changes to them apply at once.
:::

::: since 4.0.4069
`R` holds the boards of the [mailbox](page:paxnet-mailbox#setup), one per line as `name [days] [S] description`. Changes apply at once.
:::

`WRITE` takes lines until `/EX` follows. `/AB` discards the input. A text may have 8000 characters.

## Changes on trial {#trial}

What could shut the sysop out is first valid for 10 minutes when changed over the air:

```
=>l 1 db0def >
*** ok, on trial for 10 min: reconnect and enter SYSOP and COMMIT to keep it
```

1. Disconnect and connect to the node again.
2. Log in with `SYSOP`.
3. Enter `COMMIT` (up to 4.0.4073 `OK`); the answer is `*** kept`.

Without `COMMIT` PaxNet restores the previous state when the time is over. `SET TIMEOUT`, texts, beacons, search ways and convers partners take
effect at once.

::: since 4.0.4074
| Command | Effect |
|---|---|
| `PENDING` | shows the changes on trial as lines to type, with the callsign of the sysop, and the time left |
| `ROLLBACK` | restores the previous state at once, without a new connection |

If the port you are connected through has to restart or go for `ROLLBACK`, this happens after 10 s; until then PaxNet takes no changes on
trial.
:::

## Log {#log}

Logins and changes are recorded with the callsign in the log `paxon-core.log`.
