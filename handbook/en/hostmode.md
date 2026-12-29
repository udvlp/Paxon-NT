In WA8DED host mode, layer 2 runs in the TNC: it sets up connections, acknowledges and repeats. Paxon only exchanges commands and user
data with it.

## Host mode, 6PACK or KISS {#or-kiss}

| | Host mode | [6PACK](page:sixpack), [KISS](page:kiss) |
|---|---|---|
| layer 2 | in the TNC | in Paxon |
| simultaneous connections | limited by the channels of the TNC | limited by the channels in Paxon |
| AX.25 parameters, AX.25 2.2 | depending on the firmware, with its commands | page [**AX.25**](page:ax25) of the device |
| [Link inspector](page:ax25#inspector) | limited | complete |

6PACK is preferable, otherwise KISS. »The Firmware« supports host mode and KISS; 6PACK needs [firmware of its own](page:sixpack#hardware).

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC2, for example TNC2C and TNC2H | with »The Firmware« or WA8DED firmware in the EPROM |
| TNC3, for example TNC3S | host mode in the original firmware |
| DR-9400, DR-7x00, PTC-II (SCS) | a kind of device of their own, `SCS PACTOR/PR`, see [PACTOR with SCS modems](page:pactor) |
| SCS Tracker and DSP TNC | as a serial port over USB |

This information is based on the manufacturers' documents; not every device has been tried with Paxon NT.

TNCs with a proprietary host mode are not suitable, such as Kantronics KPC-3 and KAM or AEA PK-232. Run them with [KISS](page:kiss).

## Requirements {#needs}

- TNC with WA8DED host mode; the TAPR firmware of the TNC2 does not support it,
- serial port or USB adapter,
- the terminal baud rate of the TNC, usually 9600 or 38400.

## Setting up {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `Hostmode`.
2. Choose [**Port**](page:devices#serial-ports) and **Baud rate**; 38400 baud is preset.
3. Click **OK** and then **Apply**.

Paxon switches the TNC to host mode and sets your callsigns on its channels. The status changes from »Switching to hostmode« to
**Ready**.

## Initialization {#init}

**Initialization** contains commands sent on opening, **Deinitialization** those on closing; one command per line, without a leading
`Esc`. Examples for »The Firmware«:

| Line | Meaning |
|---|---|
| `T 25` | TXDELAY 250 ms |
| `P 63` | persistence |
| `W 10` | slot time 100 ms |
| `O 4` | maxframe 4 |

Paxon skips commands beginning with `C`, `D`, `I`, `M`, `Q` and `Y`, as it manages connections, callsigns, monitor and number of channels
itself. The answers of the TNC are in the monitor.

## Checking {#check}

The [monitor](page:monitor) shows only what the TNC reports in host mode. Depending on the firmware, frames with a layer 3 other than text
are missing.

## Troubleshooting {#trouble}

»TNC not responding«
:   Check power supply, cable and baud rate; on the TNC2 it is set with DIP switches.

»Switching to hostmode« persists
:   The firmware has no host mode, or the TNC is still in KISS mode. Switch it off and on again, or run it as a [KISS](page:kiss) device.

Incoming connections are refused although channels are free in Paxon
:   The channels of the TNC are in use; older firmware often has only four.
