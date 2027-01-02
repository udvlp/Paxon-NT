Besides the frames, 6PACK carries the DCD and transmit state of the TNC in real time. Channel access is therefore controlled by Paxon, and
up to seven TNCs can be run in a ring on one serial port. Paxon behaves like the FlexNet driver `6pack.dll`.

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC2, for example TNC2C and TNC2H | with the EPROM `6pack.bin` by the FlexNet group |
| TNC3S | with 6PACK firmware; the two modems are two devices in Paxon. Tried in this form. |
| Quansheng UV-K5 V3 | with 6PACK firmware; with [`PR430`](page:pr430#uv-k5) Paxon also controls the frequency |

There is a [kind of device of its own](page:pr430) for the PR430.

## Requirements {#needs}

- one or more TNCs with 6PACK firmware,
- serial port or USB adapter,
- the same baud rate for all TNCs.

A single TNC is connected as usual. In a *ring*, TXD of the computer goes to RXD of the first TNC, its TXD to the next one, and the last
one back to the computer; the manual of the TNCs has the details.

## Setting up {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `6PACK`.
2. Choose **Serial port** and **Baud rate**.
3. Enter the **TNC number**: 0 for the first or only TNC.
4. Click **OK**.
5. For every further TNC, add a device with the same serial port and baud rate and the next number.
6. Click **Apply**.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **TNC number** | position in the ring, 0 to 6 |
| **TXDELAY** | time after keying in units of 10 ms; 15 is 150 ms |
| **Persistence**, **Slottime** | p-persistent channel access, usually 63 and 10 (100 ms) |
| **Full duplex** | transmits regardless of the DCD; only with separate transmit and receive frequencies |

## Calibrating {#calibrate}

**Calibrate** under **Tools › Settings › Devices** has the TNC send a test signal for setting the deviation: four transmissions of about
15 seconds each within a minute, ended early with **Stop**.

::: tip
Use a dummy load or a free frequency.
:::

## Checking {#check}

Unlike with KISS, the TNCs respond during initialization. The status **Ready** therefore also confirms that the TNC answers.

## Troubleshooting {#trouble}

»TNC not responding«
:   Check power supply, cabling, baud rate and firmware. In a ring, a single failed TNC interrupts the communication with all of them.

»… in use by another device with other settings«
:   Devices on the same serial port have different baud rates or RTS/CTS handshake.

Reception works, the transmitter is not keyed
:   The TNC reports DCD permanently. With modems that have simple carrier detection, the squelch must be closed.
