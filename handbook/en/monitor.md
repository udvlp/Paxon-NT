The monitor shows what really happens on your radio channels: every packet you send and every packet you hear. Here you
learn to read its lines, and how to see only what interests you.

It always runs along at the bottom of the window. `F12` or a click on **Monitor** in the channel bar shows it large.

![The monitor, below it the stations heard](scene:monitor)

## Reading a line {#line}

```
[000: DL2ABC-7 > DB0ABC v DB0XYZ* I21^]
list paxon
```

| Part | Meaning |
|---|---|
| `000` | the radio channel: `0` is the first [device](page:devices) of your list, `00` its first port |
| `DL2ABC-7 > DB0ABC` | who sends to whom |
| `v DB0XYZ*` | the path; the asterisk says that `DB0XYZ` has already passed the packet on |
| `I21` | the kind of packet, here text with its numbers |
| `^` | question or answer, not important for a start |

Below it is the content in green. Blue is what you hear, red what you send yourself.

## What the packets mean {#types}

| Abbreviation | Meaning |
|---|---|
| `SABM` | “I would like to connect.” |
| `UA` | “Agreed”, also when disconnecting |
| `DM` | “No”, or “I am not connected with you” |
| `DISC` | “I am disconnecting.” |
| `I` | text, with its own number and the number of the packet expected next |
| `RR` | “Everything up to here has arrived.” |
| `RNR` | “Please wait, I cannot keep up.” |
| `REJ` | “Something is missing, send it again from here.” |
| `UI` | text to everybody, without a connection: beacons, APRS |

If you often see `REJ` or the same `I` number several times, packets get lost. If there is never a blue line after your
`SABM`, nobody hears you.

If `NET/ROM`, `FLEXNET` or `IP` is at the end, digipeaters are talking among themselves. Paxon translates APRS packets into
a readable line with position, weather or message.

## Showing only what concerns you {#filter}

Under **Tools › Settings › Monitor** you take out what is in the way, the confirmations with **Status** for example, or the
text with **Contents**. The preview beside it shows the effect at once.

**Only callsigns**
:   Only packets from or to these stations. Separate several with spaces, `DG1*` stands for all that begin like that.
    Without SSID all SSIDs are meant.

**Only channel**
:   Only this radio channel. **All channels** takes it back.

If a filter is set, the status bar of the monitor shows it. If an empty monitor surprises you, look there first.

## Recording {#record}

**File › Record monitor** writes all packets into a file for the program [Wireshark](https://www.wireshark.org/), unfiltered
and with the exact time. Chosen once more, it ends the recording. That helps when you look for a fault together with a
sysop.

Only the visible text is written by **File › Save** while the monitor is selected.

::: warning
A recording also contains the conversations of others. Only pass it on to people you trust with it.
:::
