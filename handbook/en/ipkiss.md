With IPKISS a TNC hangs on the network instead of a serial port. Each of its radio channels has an IP address of its own and is a
device of its own in Paxon.

IPKISS is built from recordings and has not been tried with a real TNC yet. Write to us whether it works for you.

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC4e by DL4SAI and DL1GJI | with the program `ipkiss`; up to three radio channels, connected by Ethernet |

An ordinary TNC on a network adapter is something else: it speaks KISS over TCP. Take the device
[Direwolf](page:direwolf#hardware) for it.

## What you need {#needs}

- the TNC4e in the same network as your computer,
- the IP address of each radio channel,
- in the TNC this computer as the destination. It sends everything it hears only there.

## Setting it up in Paxon {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `IPKISS`.
2. Under **TNC address**, enter the address of the radio channel.
3. Under **Transport**, choose `AXUDP` or `AXIP`, as IPKISS was started on the TNC.
4. Click **OK**, add the next radio channel the same way and then click **Apply**.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Transport** | `AXUDP` with port 93, or `AXIP` without ports |
| **Check the checksum of frames** | off if the TNC runs with `ipkiss -c` |
| **TXDELAY**, **Persistence**, **Slottime**, **TXTAIL** | the TNC gets them anew every minute, each radio channel its own |

## The right to it {#rights}

With `AXIP` Paxon needs a special right on every system, see [AXIP](page:axip#rights). With `AXUDP` it needs one only on Linux,
because port 93 is below 1024:

```
sudo setcap cap_net_bind_service+ep /usr/bin/paxon-core
```

The command applies to all users of the computer, and you have to repeat it after every new version. Quit Paxon afterwards and
start it again.

## It does not work? {#trouble}

»Ready«, but nothing arrives
:   Here that only means that this computer is ready. Paxon does not notice a silent TNC. Once it speaks up, the status names its
    version. Check in the TNC whether this computer is entered as the destination.

»Datagrams dropped for a wrong checksum (FCS)«
:   The TNC runs with `ipkiss -c`. Take away the check mark at **Check the checksum of frames**.
