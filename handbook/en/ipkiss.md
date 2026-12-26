IPKISS connects a TNC4e over Ethernet. Every radio port of the TNC has an IP address of its own and is a device of its own in Paxon. Channel
access is in the TNC, layer 2 in Paxon.

The implementation is based on recordings and has not been tried with a real TNC yet; feedback is welcome.

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC4e by DL4SAI and DL1GJI | with the program `ipkiss`, up to three radio ports |

Serial TNCs on a network adapter, by contrast, speak KISS over TCP and belong to the kind of device [Direwolf](page:direwolf#hardware).

## Requirements {#needs}

- TNC4e in the same network,
- IP address of every radio port,
- this computer as the destination in the configuration of the TNC; it sends received frames only there.

## Setting up {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `IPKISS`.
2. Under **TNC address**, enter the address of the radio port.
3. Under **Transport**, choose `AXUDP` or `AXIP`, according to how `ipkiss` is started on the TNC.
4. Click **OK**, add further radio ports in the same way and then click **Apply**.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Transport** | `AXUDP` with UDP port 93, or `AXIP` |
| **Check the checksum of frames** | to be switched off if the TNC runs with `ipkiss -c` |
| **TXDELAY**, **Persistence**, **Slottime**, **TXTAIL** | transferred to the TNC once a minute per radio port |

## Permission {#rights}

`AXIP` requires the permission for raw sockets on every system, see [AXIP](page:axip#rights). `AXUDP` requires one on Linux only, because
port 93 is below 1024:

```
sudo setcap cap_net_bind_service+ep /usr/bin/paxon-core
```

The capability applies to all users of the computer and has to be set again after every update. Restart Paxon afterwards.

## Troubleshooting {#trouble}

**Ready**, but nothing is received
:   The status refers to the socket; Paxon does not detect a silent TNC. As soon as the TNC responds, the status names its version. Check
    there that this computer is entered as the destination.

»Datagrams dropped for a wrong checksum (FCS)«
:   The TNC runs with `ipkiss -c`. Switch off **Check the checksum of frames**.
