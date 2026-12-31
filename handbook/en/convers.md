The convers is a conference in channels. PaxNet contains a convers server of its own with the protocol of ppconvers, which can be linked with
those of other nodes.

## Entering {#start}

At the prompt of the node, `CONVERS 7` enters channel 7, without a number channel 0. Valid are 0 to 32767.

![Channel 7 in the convers with users at two nodes](scene:convers)

- Text without `/` goes to everybody on the channel.
- `/personal Anna, Sample City` tells name and location; the server remembers the text permanently.
- `/quit` ends the convers and leads back to the prompt.

Commands can be shortened. The idle timeout of the node does not apply in the convers.

::: since 4.0.4070
The lines of the server begin with `*** `, in lower case and without a full stop, as at the [prompt](page:paxnet-visitor#prompt). On entry
it names the number of users and the channel, on leaving there is `*** 73 de db0xyz`.

- `/help who` shows the lines of the help about a command; the help writes the letters that are enough in capitals.
- `/mail` leads straight into the [mailbox](page:paxnet-mailbox) of the node, if it has one.
- A line that is only `quit`, `bye`, `exit` or `help` does not go to the channel: the server names the command with `/`.
:::

::: since 4.0.4069
Other nodes and servers disconnect users who send nothing for a long time. In the convers Paxon therefore sends an empty line 25 minutes
after your last own line; neither the others nor you see it. It does not do so in the chat of BPQ.
:::

## Channels {#channels}

| Command | Effect |
|---|---|
| `/channel 9` | joins channel 9 or makes it the current one; the others remain |
| `/leave 9` | leaves channel 9 |
| `/list` | channels with topic and users |
| `/topic Antennas` | sets the topic, `/topic @` removes it |
| `/invite dl2abc` | invites to the current channel |

## Users {#users}

| Command | Output |
|---|---|
| `/who` | channels and users |
| `/who *` | users of the current channel, in detail |
| `/who @db0abc` | users at one server |
| `/online` | all users, one per line |
| `/whois dl2abc` | details of a user |
| `/notify +dl2abc` | reports when the station appears |
| `/filter +dl3abc` | hides what it writes, `-` shows it again |

## Messages {#messages}

| Command | Effect |
|---|---|
| `/msg dl2abc text` | private message |
| `/msg #9 text` | to another channel you have joined |
| `/query dl2abc` | everything that follows goes to this station only, `/query` ends that |
| `/all text` | to all channels you have joined |
| `/me takes it down` | describes an action |
| `/away dinner` | reports you as away, `/away` ends that |

Private messages are private in the convers only. On the air anybody can read them.

## Channel modes {#modes}

Whoever opens a channel from 1 upwards is its operator. `/mode` shows the modes, `/mode +pt` sets them, `/mode -p` removes them.

| Mode | Meaning |
|---|---|
| `p` | access by invitation only |
| `t` | only operators set the topic |
| `m` | only operators write |
| `s` | number hidden from outsiders |
| `i` | channel invisible to outsiders |
| `l` | on this server only |

`/mode o dl2abc` appoints another operator.

## Display {#display}

| Command | Effect |
|---|---|
| `/width 0` | leaves line breaks to the terminal, otherwise the number of columns |
| `/charset utf8` | character set: `iso`, `ibm`, `utf8` or `ascii`; `iso` suits Paxon |
| `/verbose` | shows who comes and goes, or not |

::: since 4.0.4070
`/width` and `/charset` hold for the whole node: at the [prompt](page:paxnet-visitor#others) and in the mailbox they are `WIDTH` and
`CHARSET`.
:::

::: since 4.0.4066
Paxon shows the convers of every node in the same way: the text of a message always begins after 10 characters, in the lines that
follow and after short callsigns too.
:::

::: since 4.0.4069
Paxon shows your own lines as the server shows those of the others: with a colon behind the callsign or, as soon as a line comes without
one, without.
:::

## Network and servers {#net}

| Command | Output |
|---|---|
| `/hosts` | servers in the network with time and number of users |
| `/hosts db0def` | route to a server |
| `/links` | links of this server |
| `/sysinfo db0abc` | information from the operator |
| `/time`, `/uptime`, `/version` | time, uptime and version of the server |
| `/beep` | signal for testing |
| `/help` | list of the commands |

Which numbers are customary in a network is decided by its operators.
