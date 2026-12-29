SRP (Serial Ring Protocol by DL1GJI, called SRPM in (X)NET) runs several TNCs with up to 16 radio ports altogether in a ring on one serial
port. Channel access is in the TNCs, layer 2 in Paxon. For a single TNC,
[6PACK](page:sixpack) or [KISS](page:kiss) is the simpler choice.

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC2, for example TNC2C and TNC2H | with TRKISS in the EPROM; at most 19200 baud without modification |
| TNC3, for example TNC3S | with TRKISS; one radio port per modem |
| SCS PTC-IIpro and DR-7800 | switched over with a template, see below |

## Requirements {#needs}

- the same baud rate for all TNCs,
- ring cabling: TXD of the computer to RXD of the first TNC, its TXD to the next one, the last one back to the computer,
- serial port or USB adapter.

## Setting up {#setup}

1. Wire the TNCs as a ring according to their manual.
2. Choose **Tools › Settings › Devices**, click **Add** and choose `SRP`.
3. Choose **Serial port** and **Baud rate**; 19200 baud is preset.
4. Enter the **Ring port**. The radio ports are numbered from 0 in the order of the ring.
5. For every further radio port, add a device on the same serial port, for the second port of a TNC3 as well, and click **Apply**.
   Baud rate and RTS/CTS handshake are the same for all devices on one serial port.

TNCs by SCS have to be switched over first: on the page **KISS mode**, choose the **Template** and click **Fill in**, for one of the
devices of the ring only. Paxon sends the lines while the ring does not answer; the device closed last leaves the mode again. TNCs with
TRKISS do not need that.

The status names version and baud rate of the modem as soon as the TNCs report them.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Ring port** | radio port in the ring, from 0 |
| **TXDELAY**, **Persistence**, **Slottime**, **TXTAIL** | transferred to the TNC per radio port |

## Troubleshooting {#trouble}

»No port … in the ring«
:   The number in brackets is the number of radio ports present. Counting starts at 0.

»TNC not responding«
:   The ring is interrupted: check power supply and cabling of all TNCs and their baud rates.

»… in use by another device with other settings«
:   Devices on the same serial port have different baud rates or RTS/CTS handshake.
