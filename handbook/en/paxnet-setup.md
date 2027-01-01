This page sets up a node with one channel for users. Neighbours and further functions follow on the next pages.

## Requirements {#needs}

- At least one [suitable device](page:paxnet-overview#channels), set up and working.
- A callsign for the node. Callsigns with SSID entered under **Tools › Settings** as your own stay with the terminal; PaxNet does not take
  them.

## Switching on {#switch-on}

1. Select **Tools › PaxNet**.
2. Enter the callsign under **Callsign (without SSID)**, for example `DB0XYZ`.
3. Use **SSID from** and **to** to set the range the node listens to. It identifies itself with the first SSID.
4. Tick **Switch on PaxNet**.
5. Check under **Channels** on which channels PaxNet works and whether **Users may connect** is set there.
6. Click **OK**.

![PaxNet with callsign, SSID range and sysop password](scene:paxnet)

The dialog shows the state »Ready - DB0XYZ« once the node is running.

::: tip
Choose a generous SSID range. The [convers](page:convers-partners#call) uses a second SSID towards direct neighbours, and a
[mailbox](page:paxnet-local) can have another one. FlexNet advertises the whole range as one destination.
:::

## Testing {#test}

PaxNet appears in the dialog **Connect** as a channel of its own, »PaxNet«.

1. Select **Connection › Connect**, the channel »PaxNet« and as station the callsign of the node.
2. At the prompt `=>`, `PARMS` shows the ports with their counters, `HELP` the commands.
3. Check the connect from outside, on the air or from a second station.

Over this channel you are [sysop](page:paxnet-sysop#local) without a password. It also leads through the node: any destination PaxNet knows
can be given as station.

## Greeting and texts {#texts}

The page **Texts** contains:

| Field | Use |
|---|---|
| **Greeting** | stands after »PaxNet« and the version on the first line |
| **Answer to INFO** | location, frequencies, operator |
| **Answer to AKTUELL** | news |
| **Answer to HELP** | empty: list of the commands |

Keep the greeting short; it is sent at every connect. The fields wrap long lines on the screen only; line ends and blank lines are sent
as entered.

## Own commands {#commands}

::: since 4.0.4060
The page **Commands** contains commands of the prompt that connect to a certain station, such as the mailbox or the DX cluster, one per
line, `name [port:]callsign [digipeaters]`:

| Line | Effect |
|---|---|
| `DX DB0ABC-6` | `DX` connects as `C DB0ABC-6` does |
| `M -8` | `M` connects to SSID 8 of the node as `C -8` does, see [Mailbox](page:paxnet-local#own-ssid) |
| `BOX 2:DB0MBX-8 DB0DIG` | on port 2 over the digipeater DB0DIG |

- The name has at most 12 letters and digits and can be shortened.
- It goes before the shortened built-in commands: if `M` leads to another mailbox, the built-in one can still be reached as `MA`.
- Built-in commands written in full and `C`, `H`, `Q` and `SY` are not possible.
- `HELP` lists the own commands as long as **Answer to HELP** is empty.
- Over the air the sysop edits them with `READ M` and `WRITE M`.
:::

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **SSID from**, **to** | SSIDs of the node, 0 to 15 |
| **Disconnect after** | minutes without traffic until a user is disconnected, 0 = never by default |
| **Connections per station** | simultaneous connections of one station, 16 by default, 0 = any number |
| **Sysop password** | at least 20 characters, see [Sysop](page:paxnet-sysop#password) |

## Troubleshooting {#trouble}

»No callsign for PaxNet entered«
:   The field **Callsign (without SSID)** is empty or does not contain a valid callsign.

Stations get no answer to the connect
:   The node only listens to the SSIDs of its range. Also check the state of the device and the [monitor](page:monitor).

Stations get a `DM`
:   **Users may connect** is not set for the channel, the station is in the [block list](page:paxnet-operation#blocked), or it has reached the
    permitted number of connections.

The terminal answers instead of the prompt
:   The callsign with this SSID is also among Paxon's own callsigns.
