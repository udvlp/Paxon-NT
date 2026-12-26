With 6PACK up to seven TNCs hang on a single serial port, and Paxon controls their transmitters more precisely than with KISS.
You need it if your TNCs run with 6PACK, as they used to under FlexNet with `6pack.dll`.

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC2, for example TNC2C and TNC2H | with the EPROM `6pack.bin` by the FlexNet group; they do not have it from the factory |
| TNC3S | with 6PACK software. Its two modems are two devices in Paxon. Tried that way. |
| Quansheng UV-K5 V3 | with its 6PACK firmware; better as [`PR430`](page:pr430#uv-k5), then Paxon sets the frequency too |

There is a [device of its own](page:pr430) for the transceiver PR430.

## What you need {#needs}

- one or more TNCs with 6PACK in their EPROM,
- a serial port or a USB adapter,
- the baud rate of the TNCs, the same for all of them.

A single TNC is connected like any other. Several hang in a *ring*: the computer sends to the first, each sends to the next, and
the last sends back to the computer. What the cables for it look like is in the manual of the TNCs.

## Setting it up in Paxon {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `6PACK`.
2. Choose the **Serial port** and the **Baud rate**.
3. Enter the **TNC number**. The first TNC in the ring has 0, and so has a single one.
4. Click **OK**.
5. Add a device of its own for each further TNC, with the same serial port, the same baud rate and the next number.
6. Click **Apply**.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **TNC number** | the place in the ring, 0 to 6 |
| **TXDELAY** | the time to wait after switching the transmitter on, 25 is 250 milliseconds |
| **Persistence**, **Slottime** | how politely Paxon waits for a free frequency; 63 and 10 fit nearly always |
| **Full duplex** | transmits without waiting for a free frequency. Only if you transmit on another frequency than you hear. |

## Calibrating {#calibrate}

For setting the deviation the TNC transmits a test signal: under **Tools › Settings › Devices**, choose the device and click
**Calibrate**. For a minute the transmitter comes on four times for about 15 seconds each; with **Stop** it ends sooner.

::: tip
Transmit into a dummy load or on a free frequency while doing so.
:::

## Checking {#check}

The status is **Ready**. As every TNC reports whether it hears something, Paxon notices here, unlike with KISS, when one is
missing.

## It does not work? {#trouble}

»TNC not responding«
:   Check power, cable and baud rate. In the ring one TNC without power is enough, and all are silent. The TNC must know 6PACK and
    be set to it.

»… in use by another device with other settings«
:   Two devices on the same serial port have different baud rates. Set them all the same.

I hear others, but my transmitter does not come on
:   The TNC reports a busy frequency. Close the squelch until its lamp for receiving goes out while nobody transmits.
