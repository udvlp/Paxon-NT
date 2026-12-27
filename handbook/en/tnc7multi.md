::: since 4.0.4062
In its position for FlexNet, the TNC7multi by IfD Güttner speaks a protocol of its own. Paxon runs layer 2 and the channel access with it and
sets the modem of the TNC, without the driver `TncLink.dll` and on every system.
:::

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC7multi | 1200 baud AFSK and 9600 baud FSK, up to 115200 baud with an additional modem; USB and RS232 |

This kind of device was written after the driver of the manufacturer and has not been tried with the TNC yet; feedback is welcome. In the
positions `1k2`, `9k6` and `3` to `7`, the TNC7multi works with [KISS](page:kiss) and the KISS checksum SMACK, in position `2` in
[host mode](page:hostmode).

## Requirements {#needs}

- switch of the TNC in position `1`,
- USB cable or serial port,
- above 9600 baud an additional modem and TOS 1.16 or later.

## Setting up {#setup}

![The properties of a TNC7multi](scene:tnc7multi)

1. Set the switch of the TNC to `1`.
2. Choose **Tools › Settings › Devices**, click **Add** and choose `TNC7multi`.
3. Choose [**Serial port**](page:devices#serial-ports) and **Baud rate**, see below.
4. Choose the **Air rate (bit/s)** and enter the **Modulation (mVpp)** your transceiver needs.
5. Click **OK** and then **Apply**.

| Connection | Factory baud rate |
|---|---|
| USB, TOS 1.22 | 460800 |
| USB, older TOS | 115200 |
| RS232 | 38400 |

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Baud rate** | between computer and TNC; at least four times the air rate |
| **Air rate (bit/s)** | 1200 is AFSK, 9600 FSK; higher rates need the additional modem |
| **Modulation (mVpp)** | output voltage of the modem, 100 to 2200 mV; it determines the deviation |
| **TxFIR (0-15)** | number of the transmit filter; the default is 0 |
| **TXDELAY** | time after keying in units of 10 ms, at most 51 |
| **RxMuteD (ms)** | mutes the receiver after transmitting; a higher value helps if the transceiver delivers interference after switching over |
| **Full duplex** | transmits without waiting for a free channel |

Paxon transfers the settings when the port is opened, and again when the TNC has lost them after being switched on. The LED CON lights while
receiving, STA while transmitting.

## Troubleshooting {#trouble}

»TNC not responding«
:   The switch is not at `1`, or the **Baud rate** is not that of the connection.

»Error« with the name of the port
:   The port is missing, in use by another program, or on Linux the [permission](page:devices#serial-ports) is missing.

The transceiver does not transmit although the LED PTT lights
:   Check the PTT line and lower the modulation; some transceivers do not transmit when the voltage is too high.
