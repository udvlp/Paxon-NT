Several connections, paths through digipeaters, choice of radio channel and SSID, and what happens on exit.

## Channels {#channels}

Every connection takes a *channel* of the bar below the input area. `F1` to `F10` select channels 1 to 10, with `Shift` 11 to 20, with
`Ctrl` 21 to 30.

A yellow sheet marks unread text. The text of a channel is kept after disconnecting.

Eight channels are preset, up to 40 are possible: **Tools › Settings › General**, field **Channels**. **Lines** sets how much text is
stored per channel.

## Station and path {#path}

In the dialog **Connect**, **Station** takes the destination first, followed by the digipeater path:

| Entry | Meaning |
|---|---|
| `DB0XYZ` | direct |
| `DB0ABC DB0XYZ` | `DB0ABC` via `DB0XYZ` |
| `DL2ABC-7 DB0XYZ DB0ABC` | via `DB0XYZ`, then `DB0ABC` |

The digipeaters are listed in the order in which the frame passes them. Up to eight are allowed; `via` may stand in between.

![A path through a digipeater and one through the network of the digipeaters](drawing:path)

Digipeating along a path is acknowledged end to end: if a frame is lost on one section, the sender repeats it over the whole path.
Digipeaters with network functions (FlexNet, NET/ROM, (X)NET, BPQ) secure every section by itself. There, connect to the nearest
digipeater and continue with `c DB0ABC`.

The list of the field contains the stations called last with their radio channel.

## Radio channel {#ports}

Under **Channels** the dialog lists all [devices](page:devices) that are ready. This manual calls them *radio channels*, to
distinguish them from the channels of the bar. On the keyboard, `F1` to `F12` select them.

![The dialog »Connect«](scene:connect)

## Own callsign and SSID {#my-call}

**Own callsign** contains all callsigns with the SSIDs enabled for them. Connections to the same remote station on the same radio
channel differ only in your own callsign; Paxon therefore proposes a free SSID.

## Disconnecting {#disconnect}

**Connection › Disconnect** sends `DISC` and waits for the confirmation (**Disconnecting...**). Another **Disconnect** frees the
channel at once.

If the remote station no longer answers, Paxon reports »Link failure« once the tries are used up and frees the channel. Number and
minimum time are among the [AX.25 parameters](page:ax25#page).

## Exiting with open connections {#quit}

**Run in the background**
:   The window closes, the connections stay up. When it is opened again, the consoles also contain the text received meanwhile.

**Exit**
:   The program ends and stores the state of the connections. At the next start it resumes them, provided the remote station has not
    given them up.

## Command line {#keys}

`Esc` opens a command line: `c DB0XYZ` connects, `d` disconnects. All keys are under
[Keys, files, command line](page:reference).
