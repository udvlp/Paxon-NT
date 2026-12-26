AATiS is a German working group for amateur radio and telecommunication in schools. Its modems for packet radio plug into the USB
port and need no driver and no serial port.

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| AATiS AS296 | 1200, 4800 and 9600 baud |
| AATiS AS607 | the same |

Other kits by AATiS are no modems for this device. The transceiver PR430 has [its own page](page:pr430).

## What you need {#needs}

- the modem and a USB cable,
- a cable to the radio. For 4800 and 9600 baud it needs a data jack that is made for it.

## Setting it up in Paxon {#setup}

1. Plug the modem in and connect it to the radio.
2. Choose **Tools › Settings › Devices**, click **Add** and choose `AATiS`.
3. Leave **Modem** empty if you have only one. Otherwise choose it from the list.
4. Choose the **Mode**, see the table.
5. Click **OK** and then **Apply**.

| Mode | For |
|---|---|
| `1200` | the usual radio channel on 2 m |
| `9600`, `4800` | fast channels; the radio needs a jack for 9600 |
| `9600/1200`, `1200/9600` | for satellites, with different speeds for the two directions |

The status shows the modem, the mode and the version of its firmware.

## The right on Linux {#linux}

On Linux your user must be allowed to open the modem. The packages for Debian, Fedora and Arch see to that when they are installed.
If you unpacked the `tar.gz`, copy the file from it once by hand:

```
sudo cp 70-paxon-aatis.rules /etc/udev/rules.d/
```

Then unplug the modem and plug it in again.

## It does not work? {#trouble}

The modem is not found
:   Unplug it and plug it in again. On Linux [the right](page:aatis#linux) may be missing. No other program may be using it.

I hear others, but nobody hears me
:   Check the cable to the radio and the TXDELAY. It is at 25, that is 250 milliseconds.

I hear nothing
:   Open the squelch, and check whether the **Mode** is that of the digipeater.
