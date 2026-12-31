**Tools › Settings › Texts** holds the texts Paxon sends automatically, upon remote commands or at a key press.

## Overview {#which}

| Text | Sent |
|---|---|
| **Connect text** | after an incoming connection is up |
| **Connect text (away)** | in its place while neither a window nor Paxon Remote is connected to Paxon; empty: **Connect text** |
| **Quit text (//Q)** | upon `//quit` |
| **Information about your station (//I)** | upon `//info`: usually location, equipment and antenna |
| **News (//NE)** | upon `//news` |
| »Text macro 1« to »Text macro 10« | at a [key press](page:reading-writing#macros) |

Other empty texts are not sent; `//info` and `//news` are then answered with a note saying so.

The input field wraps long lines on the screen only. Line ends and blank lines are sent as they were entered with the Enter key.

## Placeholders {#placeholders}

`%n` stands for the name of the remote station in the [station database](page:stations), or else for its callsign, `%%` for a percent
sign.

## Texts per station {#per-station}

1. Under **Tools › Stations**, select the station and the page **Texts**.
2. Choose the text and enter the differing version.
3. **Send default text first** determines whether the general text precedes it or is replaced.

## Accented letters and length {#style}

Unless set otherwise, texts are sent in Windows-1252. Terminals with another character set show accented letters wrongly; plain letters
are the safe choice for them.

A screenful of 2000 characters occupies the channel for about 15 seconds at 1200 bit/s, not counting acknowledgements and repeats. Keep
texts that are sent automatically correspondingly short.
