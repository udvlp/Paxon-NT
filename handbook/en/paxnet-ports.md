The page **Channels** under **Tools › PaxNet** sets where the node works and what is permitted on each channel.

![The channels of PaxNet with port numbers and properties](scene:paxnet-channels)

## Port numbers {#numbers}

Users, the sysop and the lines of the settings refer to a channel by its number, 0 to 99. The default is the position in the list of
devices, counted from 0. If you change a **Port number** in the dialog, Paxon adapts the lines of neighbours, search ways and block list.

Low numbers for user channels are usual. They appear in `PARMS` and belong in the text for `INFO`. The [monitor](page:monitor#line) shows
the same number.

::: since 4.0.4067
A number behind the node in the path of a UI frame names the channel as well: with the path `DB0XYZ 2` it goes out on port 2. PaxNet takes
the number out of the path.
:::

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

## Host mode TNCs and PC/FlexNet {#access}

::: since 4.0.4066
On the channels of these devices PaxNet gives access only: stations connect to the node there, and from the prompt stations on the channel
can be reached. The channels are in the list as soon as the device runs, are switched off and have the property **access only**.

| | On these channels |
|---|---|
| possible | connects to the prompt, to destinations and neighbours on other channels, to stations on the channel, stations heard, beacons |
| not possible | neighbours, digipeating, `FIND`, `PING`, DAMA master |

- Each callsign of PaxNet takes a channel of the host mode TNC, after those of Paxon. Do not set more SSIDs than the TNC has free
  channels.
- Outwards PaxNet calls with the callsign of the user and the SSID turned round: `DL1ABC-1` becomes `DL1ABC-14`.
- Connections over these channels end when the core restarts.
- `PC/FlexNet` and PaxNet need different callsigns.
- If the TNC supports [6PACK](page:sixpack) or [KISS](page:kiss), set it up that way instead: these limits do not apply then.

The function has not been tried with a TNC or `PC/FlexNet` yet.
:::

## Access over the Internet {#internet}

Users from any address reach PaxNet through the device [AXUDP user access](page:axudp-users) without being entered there. Callsigns are not
verified on this channel. So do not use it for links: neighbours get a device [AXUDP](page:axudp) of their own.

## Login at the AXUDP user access {#login}

::: since 4.0.4074
In the properties of the device [AXUDP user access](page:axudp-users), on the page **Login**, you can have stations log in at
[PaxNet](page:paxnet-overview) first. Until then the access takes only connects to PaxNet itself from a station, and there it has the prompt
alone: no connects onwards, no digipeating, no convers, no mailbox.

1. Have PaxNet work on the port, see [Properties](page:paxnet-ports#properties).
2. Switch on **Stations log in at PaxNet with LOGIN**.
3. Under **Registered** enter on each line a callsign without SSID and then its password, at least 20 characters. It holds for every SSID.
4. Give each user their password in a confidential way, not over the air and not over the access.

The user connects to PaxNet, enters [`LOGIN`](page:paxnet-visitor#others) and answers the challenge for five positions of the password.

- The login holds for every SSID of the callsign at this address, after the disconnect and for further connects too. It ends with another
  address, after an hour without a sign of life and when you remove the callsign. A keepalive keeps it.
- After three wrong answers the callsign is locked for 60 minutes.
- To stations not logged in the access sends only what is meant for them, no beacons.
- The sysop too logs in here with `LOGIN` first, then with `SYSOP`.
- Neighbour nodes cannot log in. They need a device [AXUDP](page:axudp) with a fixed address.

AXUDP stays unencrypted: each login reveals five characters of the password, and whoever forges the address of a user logged in can send in
their name. Use long random passwords and change them now and then.
:::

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
