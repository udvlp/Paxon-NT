AXUDP carries AX.25 frames in UDP datagrams over the Internet or HAMNET. Every device forms a link to one remote station, usually a
digipeater.

## Suitable remote stations {#hardware}

| Software of the remote station | Note |
|---|---|
| (X)NET | tried with 1.39 |
| LinBPQ and BPQ32 | tried; entered by the operator with `MAP` |
| FlexNet32 | tried, with the AXUDP driver |
| `ax25ipd` on Linux | |
| Paxon NT and Paxon 3 | direct link between two terminals |

## Requirements {#needs}

The operator of the remote station has to enter the link there. To be exchanged:

| From the remote station | From you |
|---|---|
| address, for example `axudp.example.org` | callsign with SSID |
| UDP port, usually 10093 | UDP port, if requested |
| | fixed address or dynamic DNS name, if requested |

Many digipeaters learn the source address themselves; your own address is then not needed.

## Setting up {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `AXUDP`.
2. Under **Remote station (address or name)**, enter address and port.
3. The local port stays at 10093 unless agreed otherwise.
4. As the name, enter the callsign of the digipeater; it appears in the dialog **Connect**.
5. Click **OK** and then **Apply**.

![The properties of an AXUDP device](scene:axudp)

## Router and firewall {#router}

Paxon sends an empty datagram every 25 seconds to keep the NAT mapping in the router alive. For outgoing connections that is usually
sufficient.

![Two computers behind routers, and which address belongs where](drawing:axudp)

If the remote station is to reach you at any time, the router needs a port forwarding of UDP 10093 to the computer, and the computer's
firewall has to let it in.

## Several remote stations {#several}

Every remote station gets a device of its own. All can use the same local port; they are told apart by the source address.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **UDP port of the remote station** | destination port |
| **Local UDP port** | receiving port, to be entered as the destination port at the remote station; below 1024 (93 for example) Linux requires a [permission](page:ipkiss#rights) |
| **Keepalive interval in seconds (0 = off)** | interval of the empty datagrams that keep the NAT mapping alive |

## Troubleshooting {#trouble}

**Ready**, but no answer
:   The status only says that the socket is open. If the monitor shows sent frames only, the entry at the remote station is missing, or
    address and port are wrong there.

»Address … not found«
:   The name cannot be resolved: check spelling and network access.

»another device already has the remote station …«
:   Two devices have the same remote station and the same local port.

»Datagrams dropped for a wrong checksum (FCS)«
:   Data that is not AXUDP arrives at the port. Occasionally that is harmless.

::: warning
AXUDP has no authentication. Paxon accepts datagrams from the address entered only, but source addresses can be forged.
:::
