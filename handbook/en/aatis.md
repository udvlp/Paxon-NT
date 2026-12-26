The USB modems of AATiS, the German working group for amateur radio and telecommunication in schools, work as HID devices, without a
driver and without a serial port. Layer 2 and channel access run in Paxon.

## Suitable devices {#hardware}

| Device | Modes |
|---|---|
| AATiS AS296 | 1200 baud AFSK, 4800 and 9600 baud FSK |
| AATiS AS607 | same as AS296 |

The transceiver PR430 has a [kind of device of its own](page:pr430).

## Requirements {#needs}

- modem with USB cable,
- connection to the radio; for 4800 and 9600 baud a data jack with direct access to discriminator and modulator.

## Setting up {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `AATiS`.
2. **Modem** stays empty with a single modem, otherwise choose it from the list.
3. Choose the **Mode**.
4. Click **OK** and then **Apply**.

| Mode | Use |
|---|---|
| `1200` | AFSK, usual on 2 m |
| `9600`, `4800` | FSK, usual on 70 cm |
| `9600/1200`, `1200/9600` | satellite operation with different data rates for uplink and downlink |

The status names modem, mode and firmware version.

## Permission on Linux {#linux}

Access to the HID device requires a udev rule. The packages for Debian, Fedora and Arch install it; with the `tar.gz`, copy it by hand and
replug the modem afterwards:

```
sudo cp 70-paxon-aatis.rules /etc/udev/rules.d/
```

## Troubleshooting {#trouble}

The modem is not found
:   Replug it. On Linux, check the [permission](page:aatis#linux). No other program may have the modem open.

The remote station does not answer
:   Check PTT line, deviation and TXDELAY; 25 is preset, that is 250 ms.

Nothing is received
:   Open the squelch and check the **Mode**.
