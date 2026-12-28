Paxon keeps a list of all stations heard and reconstructs the text of other stations' connections from the frames on the channel.

## Stations heard {#heard}

`F12` shows the list below the monitor, the station heard last first:

![The list of the stations heard](scene:heard)

| Column | Meaning |
|---|---|
| **Last heard** | time, with the date for older entries |
| **Channel** | radio channel |
| **Path** | **direct** or the digipeaters passed |
| **Frames** | number of frames received |
| **Signal** | level and quality of the last frame, with the soundmodem and with AXUDP version 2 (there from the remote receiver) |

A double click opens **Connect** with callsign, reversed digipeater path and radio channel. The connection takes the next free channel.

**direct** only says that you receive the station without a digipeater; the reverse path may be worse.

## Following connections {#follow}

**View › Follow connection** puts the text of both directions together in the right order and removes repeats:

![DL2ABC-7 reads in the mailbox DB0ABC](scene:follow)

The window first shows the latest connection, including the frames already received; others can be chosen under **Connection**. Frames
not received are marked »frames are missing here«.

From the monitor, **Follow connection** in the context menu of a frame opens the window for its connection.

::: tip
AX.25 is unencrypted. Any station within range can follow your connections in the same way.
:::

## Ping {#ping}

::: since 4.0.4065
The ping sends five TEST frames one after the other to a station, without a connection. The other station sends each one back (AX.25 2.2):

1. Choose **Tools › Ping**, or **Ping** in the context menu of a station in the list of the stations heard.
2. Check **Station and path** (digipeaters after the callsign), **Own callsign** and **Channel**.
3. Click **Start**.

![Ping to DB0ABC: one frame got no answer](scene:ping)

The **Round trip** counts from handing the frame to the device until the answer, so it includes the wait for a free channel and both
transmissions. If nothing comes for 10 seconds after the transmission, 10 seconds longer for each digipeater, the frame counts as not
answered and the next one follows.

Stations before AX.25 2.2 often do not know `TEST` and stay silent. No answer therefore does not mean that the path is faulty. Hostmode TNCs
and PC/FlexNet are not offered: there the device makes the frames.
:::
