The AXUDP user access takes stations from any address without their being entered: for a digipeater that users reach over the Internet
or HAMNET. A link to one fixed remote station is a device [AXUDP](page:axudp) instead.

## Suitable remote stations {#hardware}

Every program that sends AXUDP with a checksum (FCS) and receives answers on the same UDP port, for example:

| Software of the remote station | To be entered there |
|---|---|
| Paxon NT | a device [AXUDP](page:axudp) with address and UDP port of the access, keepalive on |

So far the access has been tried with Paxon NT only.

## Requirements {#needs}

- a fixed address or a dynamic DNS name,
- in the router a port forwarding of the local UDP port to the computer, whose firewall has to let it in.

The users need neither: answers go to the address and port their last frame came from, and so pass their router.

## Setting up {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `AXUDP user access`.
2. The local port stays at 10093 unless agreed otherwise.
3. Click **OK** and then **Apply**.
4. Tell the users the address, the UDP port and the callsign of the digipeater.

One user access is possible per local UDP port. AXUDP devices with a fixed remote station may use the same port: what comes from one of
their addresses goes to their device, everything else to the user access.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Local UDP port** | receiving port, which the users enter as the destination port |
| **Pass on frames between these stations directly, too** | frames for a known callsign also go straight to its station; without this setting the users hear the digipeater only |

::: since 4.0.4074
Stations can also log in there with callsign and password: [Login at the AXUDP user access](page:paxnet-ports#login).
:::

## Assignment of the callsigns {#calls}

For each callsign with its SSID, Paxon remembers address and port of the last frame. What counts is the station that sent it: the last
digipeater with the H bit set, otherwise the source.

| Frame | Goes to |
|---|---|
| for a known callsign | its last address |
| SSID unknown | all stations of the same callsign with another SSID |
| UI frame for an unknown callsign, such as a beacon | all stations with a sign of life in the last 15 minutes |
| other frame for an unknown callsign | nobody |

- Every datagram is a sign of life, an empty keepalive too.
- After 24 hours without a sign of life a station is forgotten. The assignment survives a restart.
- At most 1000 stations are kept, 32 per IP address; beyond that those silent for longest are dropped.
- During a connection a callsign changes its address only after the old one has been silent for 60 seconds.

## Troubleshooting {#trouble}

**Ready**, but no station known
:   Nothing arrives: check port forwarding, firewall and what the users have entered.

A connect to a user gets no answer
:   Users become known only by a frame of their own, for example a connect or a beacon. Without a keepalive their router soon closes the
    way again.

»another device is already the user access there«
:   Two user accesses have the same local UDP port.

::: warning
AXUDP has no authentication. Without the login anybody at the user access can send under any callsign and receive its frames. Do not grant rights there by
callsign alone.
:::
