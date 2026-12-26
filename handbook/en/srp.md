SRP is the *serial ring* by DL1GJI, which (X)NET knows by the name SRPM: several TNCs with up to 16 radio channels altogether hang
on a single serial port. That is something for digipeaters. If you have a single TNC, take [KISS](page:kiss).

SRP is built from recordings and has not been tried with a real TNC yet. Write to us whether it works for you.

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC2, for example TNC2C and TNC2H | with TRKISS in the EPROM; at most 19200 baud without a modification |
| TNC3, for example TNC3S | with TRKISS; each modem is a radio channel of its own |
| SCS PTC-IIpro and DR-7800 | to be switched over with the template, see below |

## What you need {#needs}

- the TNCs, all set to the same baud rate,
- the cables for the ring: the computer sends to the first, each TNC to the next, the last back to the computer,
- a serial port or a USB adapter.

## Setting it up in Paxon {#setup}

1. Connect the TNCs to a ring as their manual shows.
2. Choose **Tools › Settings › Devices**, click **Add** and choose `SRP`.
3. Choose **Serial port** and **Baud rate**. 19200 is preset.
4. Enter the **Ring port**. The radio channels count from 0 in the order in which they hang in the ring.
5. Add a device of its own on the same serial port for each further radio channel and click **Apply**.

If a TNC has to be switched over first, one by SCS for example, go to the page **KISS mode**, choose the **Template** and click
**Fill in**. TNCs with TRKISS do not need that.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Ring port** | the radio channel in the ring, from 0 |
| **TXDELAY**, **Persistence**, **Slottime**, **TXTAIL** | the TNC gets them from Paxon, each radio channel its own |

## It does not work? {#trouble}

»No port … in the ring«
:   The number in the brackets says how many radio channels the ring has. The **Ring port** counts from 0.

»TNC not responding«
:   A TNC in the ring has no power, the cable is open, or the baud rate is not right for all of them.
