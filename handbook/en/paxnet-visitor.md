This page describes PaxNet from the point of view of a user. The commands follow the model of FlexNet.

## Connect and prompt {#prompt}

Connect to the node as to any station. It answers with version, greeting and the prompt `=>`.

![A user at the prompt of PaxNet, onwards to DB0DEF](scene:paxnet-prompt)

Commands can be shortened, upper and lower case are the same. Where several match: `C` = `CONNECT`, `D` = `DESTINATIONS`, `M` = `MAILBOX`, `MY` = `MYCALL`, `MH` = `MHEARD`,
`S` = `STAT`. An empty line brings the prompt back.

::: since 4.0.4070
The prompt, the [convers](page:convers) and the [mailbox](page:paxnet-mailbox) answer in the same form:

- Messages begin with `*** `, in lower case and without a full stop. A syntax error names the syntax,
  `*** usage: CONVERS [channel]`, an unknown word the help: `*** unknown command XYZ, H for help`.
- There is an empty line before every prompt, and answers of several lines stand between empty lines.
- What comes unasked (`TALK`, new mail, a late answer of `FIND`) stands alone between empty lines; the prompt follows once more.
- Points in time read `24.12.26 14:05`, durations `5m`, `4h05m` or `3d04h`.
- `HELP` writes the letters of each command that are enough in capitals: `MHeard`, `SETSearch`.
- An empty line ends an output that is still going out.

The words of the other parts hold here as well, written in full: `BYE` and `EXIT` as `QUIT`, `MSG` as `TALK`, `WHO` as `USERS`. A `/`
before a command does no harm: `/quit`, `/help`, `/who`.
:::

## Connecting onwards {#connect}

| Input | Effect |
|---|---|
| `C DB0DEF` | connect to DB0DEF, PaxNet selects the route |
| `C DB0DEF-5` | with SSID |
| `C 2:DL2ABC` | directly on port 2 |
| `C 2:DL2ABC DB0DIG` | on port 2 through the digipeater DB0DIG |
| `C GIESS` | NET/ROM node by its alias |
| `C -8` | the callsign of the node with SSID 8 |

::: since 4.0.4060
The operator can add [own commands](page:paxnet-setup#commands) that connect to a certain station, for example `DX` to the DX cluster.
`HELP` lists them.
:::

Without a port PaxNet looks for the route in this order: destinations of FlexNet, nodes of NET/ROM, finally stations heard.

During `link setup...` any input aborts the setup. When the destination disconnects, you are back at the prompt:

```
=>c db0net
link setup...
*** connected to DB0NET
...
*** reconnected to DB0XYZ

=>
```

| Message | Cause |
|---|---|
| `*** failure with` | no answer from the destination |
| `*** busy from` | the destination refuses the connect |
| `*** can't route` | no route known |
| `*** no such port` | unknown port number, see `PARMS` |
| `*** loop detected` | the destination is the node itself, your own callsign, or the route leads back |
| `*** too many digis` | more than six digipeaters; the node uses two of the eight fields |
| `Link failure with` | the connection to the destination has broken |

## Destinations and routes {#destinations}

| Command | Output |
|---|---|
| `DEST` | all destinations of FlexNet with SSID range and time in 1/10 s |
| `DEST DB0*` | selection, `*` and `?` as wildcards |
| `DEST < DB0ABC` | destinations through the neighbour DB0ABC |
| `DEST DB0DEF` | time and route to DB0DEF |
| `DEST DB0DEF *` | time through each neighbour |
| `DEST > DB0DEF` | route with the times of its hops |
| `NODES` | nodes of NET/ROM; in detail with `*` |
| `NODES DB0NET` | route to a node and back |
| `LINKS` | neighbours with protocol, number of destinations, cost, round trip time and state |

```
=>dest db0def
*** DB0DEF (0-3) T=2
*** route: DB0XYZ DB0ABC DB0DEF
```

The route arrives shortly after the first line, as the nodes on the way complete it.

## Finding stations {#stations}

| Command | Output |
|---|---|
| `MHEARD` | stations heard last, 25 at most |
| `MHEARD 1 DL*` | port 1 only, matching callsigns only |
| `USERS` | connections over the node |
| `FIND DL2ABC` | looks for a station |

`FIND` first looks among the connections of the node, in the convers and among the destinations: `*** DL2ABC is connected on port 19`. If the
station is not there, the node calls it on its search ways for up to 35 seconds. The answer names the port and the
digipeater the station is at, `*** DL2ABC found on port 1 via DB0ABC`, or when it was last heard. An empty line ends the search.

::: since 4.0.4061
The convers lists stations without SSID. With an SSID, `FIND DL2ABC-7`, the node therefore goes on searching and names the convers only if
it does not find the station: `*** DL2ABC-7 not found, DL2ABC is in the convers at db0abc`.
:::

::: since 4.0.4060
| Command | Output |
|---|---|
| `SETSEARCH` | search ways of `FIND`; the sysop changes them with `WRITE S` |
:::

::: since 4.0.4064
| Command | Output |
|---|---|
| `FIND DL2ABC DB0ABC` | looks for the station at DB0ABC only; the node finds the way there as with `CONNECT` |
:::

## Other commands {#others}

| Command | Output |
|---|---|
| `CONVERS 7` | enters the [convers](page:convers), here on channel 7 |
| `INFO`, `AKTUELL` | texts of the operator |
| `PARMS` | ports with name, type, connections, frames and amount of data |
| `STAT` | uptime and counters of the node |
| `BEACONS` | beacons of the node |
| `MYCALL` | callsigns of the node |
| `VERSION` | version, system and copyright |
| `SYSOP` | login of the [sysop](page:paxnet-sysop) |
| `HELP` | list of the commands or text of the operator |
| `QUIT` | disconnect |

::: since 4.0.4063
| Command | Output |
|---|---|
| `HELP FIND` | details of a command; also shortened (`H F`) and for the operator’s own commands |

The node explains the commands of the sysop only after the login.
:::

::: since 4.0.4065
| Command | Output |
|---|---|
| `LINKS *` | how long each link has been up, and its last 16 round trip times in 1/10 s, the newest first |
| `PARMS` | shows `down` instead of the number of connections for a port that has failed |
| `PARMS *` | I frames per port: sent and repeated, share without repetition, received and received again, links that failed |
| `TALK DL2ABC Hello` | sends a line to DL2ABC; without SSID to every SSID |

`TALK` reaches stations at the prompt and in the convers. A station connected onwards gets nothing, so that the line does not disturb its
data.
:::

::: since 4.0.4069
| Command | Output |
|---|---|
| `MAILBOX` | leads into the [mailbox](page:paxnet-mailbox) of the node, and so does `BBS` |

If it is switched off, the node answers `*** unknown command`.
:::

::: since 4.0.4070
| Command | Effect |
|---|---|
| `WIDTH 40` | columns of your screen; below 80 the node breaks its answers at blanks, with `0` never |
| `CHARSET utf8` | character set of your screen: `iso`, `ibm`, `utf8` or `ascii`; the lines of `TALK` arrive in it |

Without a value both show what holds, `SET` shows both. They hold in the [convers](page:convers#display) and for the lists of the
[mailbox](page:paxnet-mailbox#others) as well; the node remembers them for each callsign.

`TALK` arrives as `*** talk from DL2ABC: Hello`. The node takes its leave with `73 de DB0XYZ`.
:::

::: since 4.0.4074
| Command | Effect |
|---|---|
| `LOGIN` | login with a password on a port that asks for it, for example the [AXUDP user access](page:paxnet-ports#login) |

Until then the node answers `CONNECT`, `CONVERS`, `MAILBOX`, `TALK`, `FIND`, `WIDTH`, `CHARSET`, `SYSOP` and the operator’s own commands there
with `*** LOGIN first`. You get the password from the sysop. The challenge is that of [`SYSOP`](page:paxnet-sysop#login); Paxon answers it by
itself if a password of the type **User** with the method `BayCom` is entered for the node, see [Passwords](page:passwords).
:::

Without traffic the node disconnects after the time set, never by default, with `*** timeout`.
