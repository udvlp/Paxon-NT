With the [first connection](page:first-connection) behind you, this page is about the rest: several connections at once,
paths over other digipeaters, and who sees you under which callsign.

## Channels {#channels}

Every connection has a *channel* of its own. The bar below the input area shows them all; a click takes you there. If you
like keys: `F1` to `F10` are the channels 1 to 10, with `Shift` they are 11 to 20, with `Ctrl` 21 to 30.

A yellow sheet in front of the callsign means: something has arrived there while you were elsewhere. You can still read it
after the connection has ended, because every channel keeps its text.

There are eight channels at first and up to 40 if you want: **Tools › Settings › General**, field **Channels**. Beside it,
**Lines** says how much text each channel keeps.

## Station and path {#path}

In the dialog **Connect** you enter under **Station** whom you call, and after it through whom:

| Entry | Meaning |
|---|---|
| `DB0XYZ` | directly |
| `DB0ABC DB0XYZ` | `DB0ABC` through the digipeater `DB0XYZ` |
| `DL2ABC-7 DB0XYZ DB0ABC` | first through `DB0XYZ`, then through `DB0ABC` |

The order is the one in which your packet travels. You may write the word `via` in between, Paxon passes over it. Up to
eight digipeaters are allowed; on the air even two get slow, because each one repeats every packet.

![A path through a digipeater and one through the network of the digipeaters](drawing:path)

Modern digipeaters can do more: you connect to your nearest one and ask it for the destination, mostly with `c DB0ABC`.
Then every section takes care of its own repeats, and it works more reliably.

The stations called last are in the list of the field; Paxon selects the radio channel of last time along with them.

## The radio channel {#ports}

Under **Channels** the same dialog shows what you call on: every [device](page:devices) that is ready, by its name. Here
we call that a *radio channel*, so that it does not get mixed up with the channels of the bar. In the dialog the keys `F1`
to `F12` select it.

![The dialog “Connect”](scene:connect)

## Under which callsign? {#my-call}

**Own callsign** offers your callsigns with all SSIDs you have ticked for them. Two connections to the same station on the
same radio channel need different SSIDs, or nobody can tell them apart. That is why Paxon proposes one that is free at the
moment.

## Disconnect {#disconnect}

**Connection › Disconnect** ends the connection of the selected channel properly: Paxon signs off and waits for the
confirmation, and the status bar says **Disconnecting...**. A second **Disconnect** does not wait any longer.

If the radio path breaks down, Paxon reports “Link failure” after ten attempts in vain and frees the channel.

## Exit Paxon {#quit}

If connections are still open when you exit, Paxon asks:

**Run in the background**
:   The window closes, the connections stay. When you open Paxon again, everything is there, including what came
    meanwhile.

**Exit**
:   Paxon stops but remembers the connections. If you start it again soon, it takes them up if the other station has
    waited that long.

## With the keyboard {#keys}

`Esc` opens a command line. In it `c DB0XYZ` connects and `d` disconnects. All keys are on the page
[Keys](page:reference).
