::: since 4.0.4068
A PACTOR modem by SCS takes Paxon to shortwave: PACTOR and packet are two radio channels of one device. Paxon recognizes the type of the
modem itself and reaches it over the serial port, USB or the network.
:::

## Suitable devices {#hardware}

| Device | Radio channels |
|---|---|
| DR-9400 | `DR-9400 Packet` and `DR-9400 PACTOR`; over the network as well |
| DR-7000, DR-7400, DR-7800 | one packet port and one PACTOR port |
| PTC-II, PTC-IIpro, PTC-IIe, PTC-IIex, PTC-IIusb | PACTOR and the packet ports of the built-in modems |

This information is based on the manufacturer's documents; the DR modems have not been tried with Paxon NT yet. Tracker and DSP TNC have no
PACTOR; use [KISS](page:kiss) or [host mode](page:hostmode) for them.

## Requirements {#needs}

- modem with WA8DED host mode in its firmware, as delivered by SCS,
- serial port, USB or, with the DR-9400, a network connection,
- the baud rate the modem is set to.

## Setting up {#setup}

![The properties of a PACTOR modem](scene:pactor)

1. Choose **Tools › Settings › Devices**, click **Add** and choose `SCS PACTOR/PR`.
2. Under **Port**, choose the [serial port](page:devices#serial-ports), or enter the address of the DR-9400 with the port 3000, for example
   `pxdragon-lan:3000`, over Wi-Fi `pxdragon-wlan:3000`.
3. With a serial connection, choose the **Baud rate**; 38400 baud is preset.
4. Click **OK** and then **Apply**.

Once the modem is **Ready**, the dialog names its radio channels with the type recognized. A modem already set up as `Hostmode` keeps
running unchanged; the IDs of its radio channels also stay the same after changing to `SCS PACTOR/PR`.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Modulation (packet)** | `R300` and `R600` are robust packet on shortwave, `1200` AFSK, `9600` FSK; **unchanged** leaves the setting of the modem |
| **TXDELAY (packet, ms)** | delay after keying the transmitter, up to 30000 ms; 0 leaves the setting of the modem |
| **Show PACTOR connections of other stations** | listen mode on the PACTOR channel |
| **Initialization**, **Deinitialization** | further host mode commands, see [Host mode TNC](page:hostmode#init) |

Paxon sets modulation and TXDELAY on the DR modems only. With the PTC-II, the commands for them go into the **Initialization**. There too,
the DR-9400 expects times in milliseconds.

## Connecting {#connect}

In the dialog **Connect**, choose the radio channel for PACTOR or for packet. During a PACTOR connection, two commands control the direction of
transmission:

| Command | Key | Effect |
|---|---|---|
| **Connection › Pactor › ChangeOver** | `Ctrl+Y` | hands over the direction once everything has been sent |
| **Connection › Pactor › BreakIn** | `Ctrl+B` | takes the direction from the other station |

## Troubleshooting {#trouble}

»TNC not responding«
:   Check power supply, cable and **Baud rate**, on the network address and port. No other program may be using the modem.

Another program no longer recognizes the DR modem
:   On opening, Paxon switches the PTC-II compatibility off (`PTCC 0`) so that the modem tells its type; programs such as AirMail need it.
    It is not saved: switch the modem off and on again, or enter `PTCC 1` in terminal mode.

No connection is made in PACTOR
:   Check frequency, sideband and audio level on the transceiver; Paxon does not set them.
