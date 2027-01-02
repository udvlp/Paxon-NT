In KISS mode the TNC handles modem, HDLC and channel access, layer 2 runs in Paxon. Nearly all TNCs support KISS, including those built
into some radios.

::: since 4.0.4070
The kind of device is called `KISS serial`; up to version 4.0.4069 it was `KISS`.
:::

If there is 6PACK firmware for the TNC, [6PACK](page:sixpack) is preferable: the TNC then reports DCD and transmit state in real time, and
Paxon notices whether it answers.

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC2 and clones, for example TNC2C, TNC2H, PacComm Tiny-2, MFJ-1270 | switched over with a [template](page:kiss#kiss-mode) |
| Kantronics KPC-3, KPC-3 Plus, KPC-9612 | switched over with `INTFACE KISS` and `RESET` |
| TNC3S and TNC31S | with KISS software; with two modems a device each with its own **KISS port** |
| SCS PTC-II, Tracker and DR-7800 | switched over with `@K` |
| NinoTNC N9600A | always in KISS mode, 57600 baud over USB |
| Mobilinkd TNC3 and TNC4 | always in KISS mode, over USB |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | built-in TNC, see [Kenwood](page:kiss#kenwood) |

This information is based on the manufacturers' documents; not every device has been tried with Paxon NT.

## Requirements {#needs}

- TNC with KISS mode, connected to the radio,
- serial port or USB adapter,
- the terminal baud rate of the TNC.

## Setting up {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `KISS serial`.
2. Choose [**Serial port**](page:devices#serial-ports) and **Baud rate**.
3. If the TNC does not start in KISS mode, enter the commands for switching it over on the page **KISS mode**, see below.
4. Click **OK** and then **Apply**.

## Switching to KISS mode {#kiss-mode}

When opening the device, Paxon can send commands to the command interpreter of the TNC, and again when the TNC falls back into it:

![The page »KISS mode« with the template for a TNC2](scene:kiss-mode)

1. Choose a **Template**, »TNC2 (TAPR)« or »TNC2 (TheFirmware)« for example.
2. **Fill in** puts its commands under **Lines before operation**. They can be changed and extended, one command per line.
3. **Leave KISS when closing** switches the TNC back to its previous mode at the end.

## Kenwood radios {#kenwood}

TH-D72, TH-D74, TH-D75 and TM-D710 have a built-in TNC that appears as a serial port.

1. Add a `KISS serial` device with this port.
2. On the page **KISS mode**, choose the template of the radio.
3. Set **Data band** and **Air rate (bit/s)** (1200 or 9600) and click **Fill in**.
4. Click **OK** and then **Apply**.

The frequency is set on the radio, on the data band. The templates were made from the Kenwood manuals and have not been tried with the
radios yet; feedback is welcome.

::: since 4.0.4074
There is a template for the built-in TNC of the TS-2000 as well. The data band and the TNC itself are set on the radio:

| Menu | Setting |
|---|---|
| 46 | data band: MAIN or SUB |
| 47 | air rate: 1200 or 9600, as in the template |
| 55 | ON switches the TNC on, the display shows »PKT« |
| 56 | baud rate of the COM connector, as **Baud rate** in Paxon |

While menu 55 is ON, no other program can control the radio over the COM connector.
:::

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **KISS port** | radio port of TNCs with several modems, otherwise 0; one device per port |
| **KISS checksum** | secures the serial line: a frame damaged there is dropped and repeated by layer 2; the TNC must support the same method (SMACK, or RMNC as with FlexNet) |
| **TXDELAY** | time after keying in units of 10 ms; 25 is 250 ms |
| **Send parameters to TNC** | transfers TXDELAY, persistence and slot time to the TNC; without the check mark its own values apply |
| **RTS/CTS handshake** | hardware flow control, only if the TNC supports it |

::: since 4.0.4065
**TNC signals the end of sending (ACKMODE)** has the TNC confirm each frame once it has been sent. T1 then starts only at that moment,
even if the TNC waits a long time for a free channel; without ACKMODE Paxon estimates it from length and air rate. The TNC must support
ACKMODE, as the NinoTNC does. If the confirmations fail to come, Paxon goes back to sending without ACKMODE. It cannot be combined with a
KISS checksum. The function has not been tried with a TNC yet.
:::

## Troubleshooting {#trouble}

»Error« with the name of the port
:   The port is missing, in use by another program, or on Linux the [permission](page:devices#serial-ports) is missing.

**Ready**, but nothing is received
:   KISS has no feedback, so Paxon cannot detect a silent TNC. Check baud rate and KISS mode. If the DCD indicator of the TNC does not
    respond, squelch, audio level or cable are the cause.

The transmitter is not keyed
:   Check the PTT line. While the DCD is permanently active, the TNC does not transmit.
