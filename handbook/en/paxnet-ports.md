The page **Channels** under **Tools › PaxNet** sets where the node works and what is permitted on each channel.

![The channels of PaxNet with port numbers and properties](scene:paxnet-channels)

## Port numbers {#numbers}

Users, the sysop and the lines of the settings refer to a channel by its number, 0 to 99. The default is the position in the list of
devices, counted from 0. If you change a **Port number** in the dialog, Paxon adapts the lines of neighbours, search ways and block list.

Low numbers for user channels are usual. They appear in `PARMS` and belong in the text for `INFO`. The [monitor](page:monitor#line) shows
the same number.

## Properties {#properties}

The box in the list switches PaxNet on for the channel. For the channel selected:

| Setting | Effect |
|---|---|
| **Users may connect** | off: only neighbours and what comes through them; for link channels |
| **Only for PaxNet, not for Paxon** | the terminal accepts no connects there and does not offer the channel for connecting |
| **Find FlexNet neighbours by itself** | see [FlexNet](page:paxnet-neighbours#flexnet) |
| **NET/ROM: send and accept NODES** | see [NET/ROM](page:paxnet-neighbours#netrom) |
| **DAMA master** | PaxNet polls the users of the channel |

Without **Only for PaxNet, not for Paxon** terminal and node share the channel; the callsigns decide who gets a connect.

## Access over the Internet {#internet}

Users from any address reach PaxNet through the device [AXUDP user access](page:axudp-users) without being entered there. Callsigns are not
verified on this channel. So do not use it for links: neighbours get a device [AXUDP](page:axudp) of their own.

## DAMA {#dama}

As DAMA master PaxNet polls the connected stations in turn; they transmit only when asked. This avoids collisions on channels where the
users do not hear each other.

- Stations with data are polled more often, idle ones only every 10 seconds.
- Every 30 seconds the master leaves a pause for new connects.
- Only one master may operate on a channel. Leave DAMA off on link channels.

Users need not switch DAMA on in Paxon; their terminal recognizes the master by its frames.

::: more
The function has been tested with (X)NET as slave, not yet with a TNC on a radio channel.
:::

## Several channels on one transmitter {#shared}

Channels that share a transmitter or an antenna must not transmit at the same time. **Channels on one transmitter, per line** takes the
port numbers and the baud rate on the air for each transmitter:

```
1 2 9600
```

The channels then transmit in turn. Paxon calculates the air time from length and baud rate; 1200 bit/s apply without one. Soundmodems on
the same radio already coordinate by themselves.

## Transmit parameters {#tx}

TX delay, persistence and slot time belong to the device and are found under **Tools › Settings › Devices**. The sysop can also change the
TX delay [over the air](page:paxnet-sysop#commands).
