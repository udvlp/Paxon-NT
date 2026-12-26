The monitor shows all AX.25 frames sent and received on the radio channels. It runs at the bottom of the window; `F12` or **Monitor**
in the channel bar shows it in full size.

![The monitor, below it the stations heard](scene:monitor)

## Structure of a line {#line}

```
[000: DL2ABC-7 > DB0ABC v DB0XYZ* I21^]
list paxon
```

| Part | Meaning |
|---|---|
| `000` | radio channel: `0` is the number of the [device](page:devices#order), `00` the port on it |
| `DL2ABC-7 > DB0ABC` | source and destination |
| `v DB0XYZ*` | digipeater path; `*` marks digipeaters that have already repeated the frame (H bit) |
| `I21` | frame type with N(R) and N(S), here N(R) = 2 and N(S) = 1; `RR`, `RNR`, `REJ` and `SREJ` have N(R) only |
| `^` | command/response and poll/final, see below |

| Character | C/R | P/F |
|---|---|---|
| `^` | command | 0 |
| `+` | command | 1 (poll) |
| `v` | response | 0 |
| `-` | response | 1 (final) |

The content is below the header in green. Received frames are blue, sent ones red.

## Frame types {#types}

| Type | Function |
|---|---|
| `SABM`, `SABME` | connection setup with modulo 8 (AX.25 2.0) or modulo 128 (AX.25 2.2) |
| `UA` | confirms `SABM`, `SABME` and `DISC` |
| `DM` | connection refused, or no connection exists |
| `DISC` | disconnect |
| `I` | information frame, numbered and to be acknowledged |
| `RR` | receive ready, acknowledges all frames up to N(R) - 1 |
| `RNR` | like `RR`, but not ready to receive |
| `REJ` | requests all frames from N(R) on again |
| `SREJ` | requests only the frame N(R) again (AX.25 2.2) |
| `FRMR` | protocol error |
| `XID`, `TEST` | negotiation of parameters, test of the link |
| `UI` | datagram without connection and acknowledgement: beacons, APRS |

Frequent `REJ` and I frames sent repeatedly with the same N(S) point to transmission errors or collisions. If a `SABM` remains
unanswered, the remote station does not receive you, or you do not receive its answer.

Frames with a layer 3 other than text are labelled at the end, with `NET/ROM`, `FLEXNET` or `IP` for example. What NET/ROM and FlexNet
nodes tell each other is displayed as readable lines, [APRS frames](page:beacon-aprs#others) are decoded.

## Filters {#filter}

Under **Tools › Settings › Monitor**, frame types and contents can be hidden, with **Status** for example all frames without user data.
The preview beside it shows the effect.

**Only callsigns**
:   Frames from or to these callsigns, separated by spaces. `DG1*` stands for all callsigns beginning like that; without SSID all SSIDs
    are meant.

**Only channel**
:   Frames of one radio channel. **All channels** removes the restriction.

An active filter is shown in the status bar of the monitor.

## Recording {#record}

**File › Record monitor** writes all frames, unfiltered and with timestamps, to a file (pcapng) for [Wireshark](https://www.wireshark.org/). The
same command ends the recording.

**File › Save** saves the displayed text while the monitor is selected.

::: warning
Recordings also contain the traffic of other stations. Pass them on selectively only, to a sysop for troubleshooting for example.
:::
