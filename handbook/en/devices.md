A *device* connects a radio channel or a remote station on the network. This page covers what applies to all kinds; how to choose one is
under [Choosing a device](page:choose-device).

![The list of devices: two are ready, one has an error](scene:devices)

## Adding devices {#add}

1. Choose **Tools › Settings › Devices** and click **Add** (the plus).
2. Choose the kind of device.
3. Set the properties and confirm with **OK**.
4. Click **Apply**. Only now does Paxon open the device; the result is in the column **Status**.

**Properties** opens the settings again. Without its check mark a device stays in the list but is switched off.

::: since 4.0.4074
TXDELAY, persistence, slot time, full duplex and the parameters of the page **AX.25** apply from **Apply** on; existing connections
are kept. With the soundmodem this goes for the **Transmit level** and the boost of 2200 Hz as well. An AATiS modem and a TNC with IPKISS are
opened anew for TXDELAY, persistence and slot time, and their connections end.

No device has a field for TXTAIL any more; the hold after the last frame is always 0. A TNC knows itself when the last bit has been sent, and
the soundmodem releases the PTT as soon as the sound card has played everything.
:::

## Status {#status}

| Status | Meaning |
|---|---|
| **Ready** | device opened |
| **Error** | with the cause, see [Troubleshooting](page:help#devices) |
| **Disabled** | check mark not set |
| **Inactive** | newly entered, not opened with **Apply** yet |

The antenna symbol at the right of the menu bar summarises the state and opens this page.

**Ready** refers to the interface to the device, not to the radio path. With KISS and AXUDP, Paxon does not notice a silent partner, as
neither protocol provides for any feedback.

## Checking {#check}

::: since 4.0.4066
**Check** shows what Paxon can tell about the selected device without sending, and keeps it up to date. Below the list stands what to do
about the selected point. The device is checked as it was last set with **Apply**.

![Check of a soundmodem whose recording is overdriven](scene:port-check)

| Point | What is checked |
|---|---|
| **Device** | whether the interface, sound card or network connection is open |
| **TNC** | whether the TNC answers; with KISS and IPKISS only a received frame shows it |
| **Level** | with the soundmodem, whether the last frame had at least -30 dB and the recording is neither silent nor overdriven |
| **Channel** | whether the channel has been busy without a break for at least 3 minutes |
| **Damaged** | with the soundmodem the share of damaged frames, 20 % at most; from 20 frames on |
| **Heard** | the number of stations in the last hour |
| **Air time** | whether maxframe frames of 256 bytes take 10 s at most, but longer than TXDELAY |

**open** means that the point cannot be judged (yet).

The devices do not report whether the PTT switches. The answer to a ping shows it: enter a station and click **Send Ping**. Paxon then
sends a TEST frame, see [Ping](page:heard-follow#ping). Hostmode TNCs and PC/FlexNet cannot do that.
:::

## Name {#name}

Every device can be given a **Name** in its properties, for example »70 cm« or the callsign of the digipeater. In the list it follows the
status, in the dialog **Connect** it takes the place of the serial port or the address; with Hostmode and PC/FlexNet it follows the name of
the radio channel. A new name takes effect with **Apply**, existing connections are kept.

## Order {#order}

The arrow buttons change the order. It determines the arrangement in the dialog **Connect** and the device number in the
monitor, starting with `0`, unless the radio channel has been given another [port number](page:paxnet-ports#numbers).

::: since 4.0.4070
A device can also be dragged to another place in the list with the mouse. `Esc` cancels the drag.
:::

## Several devices {#several}

Up to 32 devices are possible. The following can be shared:

- a local UDP port by several AXUDP devices with different remote stations,
- a serial port by several KISS, 6PACK or SRP devices with different numbers, but the same baud rate and RTS/CTS handshake,
- a [sound card](page:soundmodem#shared) by several soundmodems, for example two radios on the left and right channel, or 1200 and
  9600 bit/s on one.

Other programs cannot use a serial port at the same time that Paxon has opened. For them Paxon provides a
[KISS and an AGWPE server](page:other-programs).

::: since 4.0.4074
If two devices hear the same radio channel, for example a soundmodem and the TNC of a handheld, only one of them answers. A connection stays
with the device that has accepted the connect; the other one listens. If the first no longer hears the remote station, the other accepts its
third connect. Paxon recognises the shared channel by both receiving the same frames; there is nothing to set. Devices with a layer 2 of their
own (host mode, FlexNet) are excepted, as they answer by themselves.
:::

## Serial ports {#serial-ports}

The properties list the ports present. To find a USB adapter, compare the list before and after plugging it in.

::: since 4.0.4074
A device plugged in while the properties are open appears in the list by itself after a few seconds, sound cards, sound chips for the PTT and the
modems of AATiS included.
:::

| System | Example |
|---|---|
| Linux | `/dev/ttyUSB0`, `/dev/ttyACM0` |
| macOS | `/dev/cu.usbserial-1420` |
| Windows | `COM3` |

On Linux the user must be in the group `dialout` (Arch Linux: `uucp`). The change takes effect at the next login:

```
sudo usermod -aG dialout $USER
```

## AX.25 parameters {#ax25}

For devices whose layer 2 runs in Paxon, the properties include the page **AX.25**. The parameters and their effect are described under
[AX.25 and link inspector](page:ax25).

## Calibrating {#calibrate}

**Calibrate** sends a test signal for setting the deviation, for a minute or until **Stop**. It is available for
[6PACK](page:sixpack#calibrate), SRP and PR430 while the device runs. With the soundmodem the
[test signal](page:soundmodem#test-signals) can be chosen.

## Extensions {#extensions}

::: since 4.0.4067
An *extension* brings an additional modem that is not part of Paxon. It is a folder with a program for each operating system:

1. Create the folder `extensions` in the [folder of the settings](page:reference#files) if it does not exist yet.
2. Copy the folder of the extension into it and open **Tools › Settings** again.
3. The extension is now listed by its name under **Add**. Its own settings are on the first page of the properties.

The program runs with the rights of Paxon. Use only extensions from sources you trust.

A [backup](page:backup) does not contain extensions.
:::

## Removing devices {#remove}

**Remove** (the cross) deletes the selected device. Connections on it end with **Apply**.
