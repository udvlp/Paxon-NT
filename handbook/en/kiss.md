A TNC is a modem for radio. In KISS mode it only turns tones into data, Paxon does everything else. Nearly every TNC can do
KISS, also those built into some radios.

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC2 and its clones, for example TNC2C, TNC2H, PacComm Tiny-2, MFJ-1270 | switched over with the template, see [below](page:kiss#kiss-mode) |
| Kantronics KPC-3, KPC-3 Plus, KPC-9612 | switched over with the lines `INTFACE KISS` and `RESET` |
| TNC3S and TNC31S | with KISS software, with two modems a device each with its own **KISS port** |
| SCS PTC-II, Tracker and DR-7800 | switched over with the line `@K` |
| NinoTNC N9600A | always in KISS mode, 57600 baud on the USB |
| Mobilinkd TNC3 and TNC4 | always in KISS mode, over the USB cable |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710 | TNC built in, see [Kenwood](page:kiss#kenwood) |

These are examples from what the makers say; not every one of them has been tried with Paxon NT.

## What you need {#needs}

- the TNC with power and a cable to the radio,
- a serial port or a USB adapter for it,
- the baud rate at which it talks to the computer. It is in its manual, often it is 9600.

## Setting it up in Paxon {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `KISS`.
2. Choose the **Serial port**. What it is called is under [Managing devices](page:devices#serial-ports).
3. Choose the **Baud rate**.
4. If your TNC is not in KISS mode already, go to the page **KISS mode**, see below.
5. Click **OK** and then **Apply**.

## Switching to KISS mode {#kiss-mode}

Many TNCs start with a user interface of their own and have to be switched over first. Paxon does that every time it opens
them:

![The page »KISS mode« with the template for a TNC2](scene:kiss-mode)

1. Choose a **Template**, »TNC2 (TAPR)« or »TNC2 (TheFirmware)« for example.
2. Click **Fill in**. The commands are then under **Lines before operation**.
3. With **Leave KISS when closing** the TNC is as before after Paxon.

If no template fits, enter the commands from the manual of your TNC, one line for each command.

## Kenwood radios {#kenwood}

TH-D72, TH-D74, TH-D75 and TM-D710 have a TNC built in. On the USB cable the radio appears as a serial port.

1. Add a `KISS` device with this port.
2. On the page **KISS mode**, choose the template with the name of your radio.
3. Choose the **Data band**, that is, which side of the radio does data, and the **Air rate (bit/s)**.
4. Click **Fill in**, **OK** and **Apply**.
5. On the radio, set the data band to the frequency of the digipeater.

These templates come from the manuals of Kenwood and have not been tried with the radios yet. Write to us whether it works
for you.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **KISS port** | with TNCs that have several radio ports the one you want, otherwise 0. Add a device for each port. |
| **KISS checksum** | protects the line to the computer. Switch it on only if the TNC knows the same one: SMACK or RMNC. |
| **TXDELAY** | the time to wait after switching the transmitter on, 25 is 250 milliseconds |
| **Send parameters to TNC** | Paxon gives the TNC these times. Without the check mark its own apply. |
| **RTS/CTS handshake** | only if the manual of the TNC demands it |

## It does not work? {#trouble}

»Error« with the name of the port
:   It does not exist, or another program is using it. On Linux the [right to it](page:devices#serial-ports) may be missing.

»Ready«, but nothing arrives in the monitor
:   The TNC is not in KISS mode yet, or the baud rate is wrong. Paxon cannot notice an error there, because a TNC in KISS mode
    says nothing of its own. Also open the squelch: does the lamp for receiving light up on the TNC?

I receive, but my transmitter does not come on
:   Check the cable between TNC and radio, and the TXDELAY.
