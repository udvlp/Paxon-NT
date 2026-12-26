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
