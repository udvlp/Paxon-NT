A neighbour is another node with which PaxNet keeps a permanent connection and exchanges destinations. Both operators enter the link.

![Four nodes with FlexNet and NET/ROM, and what DB0XYZ knows of them](drawing:paxnet-net)

## Entering neighbours {#add}

1. Set up the link as a device, for example [AXUDP](page:axudp).
2. Under **Tools › PaxNet**, page **Channels**, read the port number of the channel.
3. On the page **Neighbours** enter one line per neighbour.
4. On pure link channels untick **Users may connect**. The neighbour and everything that comes through it is still admitted.

![Three neighbours: FlexNet, NET/ROM and a mailbox](scene:paxnet-neighbours)

Format of a line: `port callsign [digipeaters] [kind] [number] [character]`

| Line | Neighbour |
|---|---|
| `2 DB0ABC` | FlexNet on port 2 |
| `1 DB0ABC DB0DIG` | FlexNet on port 1 through the digipeater DB0DIG |
| `3 DB0NET NETROM 192` | NET/ROM with quality 192 |
| `3 DB0NET INP3` | NET/ROM with INP3 |
| `1 DB0MBX-8 LOCAL` | station without a network protocol, see [Mailbox at the node](page:paxnet-local) |

## FlexNet {#flexnet}

Costs are times in 1/10 s. PaxNet measures each link continuously and selects the route with the smallest sum. A character at the end of
the line restricts what is advertised:

| Character | Effect |
|---|---|
| `-` | the neighbour itself is not advertised |
| `!` | the destinations of the neighbour are not advertised |
| `>` | both |
| `)` | both, and users do not see the neighbour |
| `+` | cost raised by 2000, fallback route only |
| `=` | the destinations of the neighbour are not advertised, and it gets no destinations itself |
| `<` | the neighbour gets no destinations |

::: since 4.0.4070
When a route fails or gets worse, PaxNet takes another one at once if its cost shows that it does not lead back through PaxNet itself.
Otherwise it withdraws the destination and waits until the neighbours know: 30 s and two round trips of the slowest link, up to 5 minutes
while the advertised costs still rise. For that time the destination is missing from the list.

A link that fails more than three times in an hour costs 20 more for each further failure, until that
failure is an hour old. If PaxNet has to repeat frames, the cost rises with their share: if every second frame goes out twice, the own
round trip counts one and a half times, four times at most. If a link suddenly gets slower, its cost rises after three measurements.

If a connect request comes back to PaxNet through other nodes, or the link fails during the setup, PaxNet tries once more over another
route. If there is none, the caller is refused at once. If the station called does not answer or refuses, it remains at one attempt.
:::

With **Find FlexNet neighbours by itself** on the page **Channels**, nodes on a common channel call each other with UI frames to `FLXNET` and
set up the link without an entry. This suits channels on which only known nodes operate.

::: since 4.0.4071
A station found this way counts as a node only once it has sent the FlexNet init on the link. Until then it has the rights of a user
only: if it connects to PaxNet and sends text, or nothing for 30 seconds, it gets the prompt.
:::

## NET/ROM {#netrom}

1. On the page **Network** enter an **Alias** of six characters at most. Without an alias NET/ROM is switched off.
2. Enter the neighbour with `NETROM` and the quality, or with `INP3`.
3. Set **NET/ROM: send and accept NODES** for the channel if broadcasts are wanted there. With INP3 the neighbours exchange their
   destinations over the link.

PaxNet reaches NET/ROM neighbours and the nodes behind them over circuits, FlexNet destinations over layer 2.

## Other side {#other-side}

In the examples PaxNet is DB0XYZ at `paxnet.example.org`; both sides use UDP port 10093.

### (X)NET {#xnet}

In `AUTOEXEC.NET`, port 1:

```
att ip0 axudp 1 1 l10093 d10093 <IP of DB0XYZ>
router flexnet add 1 DB0XYZ
```

For NET/ROM and INP3 instead of the second line:

```
po 1 acon 1
po 1 quality 200
router bc add 1 DB0XYZ
```

(X)NET always answers to the address and port entered. Behind NAT, port forwarding is therefore required on the side of PaxNet.

### LinBPQ {#linbpq}

In `bpq32.cfg` for NET/ROM:

```
PORT
 PORTNUM=2
 ID=AXUDP
 DRIVER=BPQAXIP
 QUALITY=200
 CONFIG
 UDP 10093
 BROADCAST NODES
 MAP DB0XYZ paxnet.example.org UDP 10093 B
ENDPORT

ROUTES:
DB0XYZ,200,2
***
```

INP3 needs `ENABLEINP3=1` in the port, the route `DB0XYZ,200,2,0,0,0,1` and globally `PREFERINP3ROUTES=1`. LinBPQ discards frames of stations
without a `MAP` entry; connections over NET/ROM are not affected.

### FlexNet32 {#flexnet32}

1. Add a channel with the AXIP driver in FlexNet. Enter IPv4 address and UDP port of PaxNet and the own port; the default is 93.
2. Enter DB0XYZ as a link on this channel.

FlexNet32 checks sender address and port. Behind NAT the router must leave the port unchanged.

### PaxNet {#paxnet}

Both sides enter the device and the line of the neighbour. If the line is missing on one side, the node appears there as an ordinary user
at the prompt.

## Search ways for FIND {#find}

`FIND` calls on all channels on which users may connect. Entries under **Search ways for FIND** replace this default, for example `1` for
port 1 directly and `1 DB0DIG` through a digipeater.

The search way `14 DB0ABC` leads through a neighbouring node: it passes the call on and so finds stations at its user access. With FlexNet the
SSID of the user port belongs to it, for example `14 DB0ABC-3`. Each user access is a search way of its own; the answer names the one the
station is at.

::: since 4.0.4064
The node in the search way need not be a neighbour: PaxNet inserts the nodes on the way to it itself, as with `CONNECT`, even if the way
leads over another port. The port entered applies if PaxNet hears that node there directly or knows no way to it.
:::

PaxNet itself passes on the search of another node for a station it does not know, on all ports for users.

## Network settings {#settings}

| Setting | Meaning |
|---|---|
| **Alias** | name in NET/ROM, empty: no NET/ROM |
| **Send NODES every** | interval of the broadcasts in minutes, 60 by default, 0 = never |
| **Horizon** | FlexNet destinations with this time or more are left out, 16 to 5000, 3000 by default |
| **Search ways for FIND** | ports and digipeaters for `FIND` |

## Troubleshooting {#trouble}

The state is shown by `LINKS` at the prompt and by **View › PaxNet Status**, the frames by the [monitor](page:monitor).

State **connecting**
:   The neighbour does not answer. Check the link, the port number and the callsign including its SSID.

State **waiting**
:   Layer 2 is up, the network protocol does not answer: the entry is missing on the other side, or it is set up for the other protocol.

State **connected**, but no destinations
:   After the setup the first exchange takes up to a few minutes with FlexNet. If the list stays empty, a character in the line of the other
    side holds the destinations back.

Cost 600 shortly after the setup
:   The time has not been measured yet. The value drops with the next measurements. After a failure of the link FlexNet
    shows its users higher costs for longer, as its mean begins with 600; PaxNet takes this out from version 4.0.4070 on.

»Line not understood«
:   The order of the entries is wrong, or the port number is missing.
