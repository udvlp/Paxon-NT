With AXUDP the packets travel through the Internet instead of over the air, or through HAMNET, the network of the radio
amateurs. You need no radio, only a digipeater or a friend who enters you at their end.

## Suitable remote stations {#hardware}

Most programs for digipeaters can do AXUDP, and some for radio amateurs at home:

| Program of the remote station | Note |
|---|---|
| (X)NET | tried with 1.39 |
| LinBPQ and BPQ32 | tried; the operator enters you in its list `MAP` |
| FlexNet32 | tried, with its driver for AXUDP |
| `ax25ipd` on Linux | |
| Paxon NT and Paxon 3 | two friends directly with each other, without a digipeater |

## What you need {#needs}

Write to the operator of the digipeater and exchange:

| You get from them | They get from you |
|---|---|
| the address, `axudp.example.org` for example | your callsign |
| the UDP port, often 10093 | your UDP port, if they ask for it |
| | your address, if it is a fixed one |

If you have no fixed address at home, a provider of dynamic names (DynDNS) helps. Many digipeaters do without; ask the
operator.

## Setting it up in Paxon {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `AXUDP`.
2. Under **Remote station (address or name)**, enter the address, and its port beside it.
3. Leave the local port at 10093 unless something else is agreed.
4. Give the device a name, best the callsign of the digipeater. It is in the dialog **Connect** later.
5. Click **OK** and then **Apply**.

![The properties of an AXUDP device](scene:axudp)

Now call the digipeater as described under [The first connection](page:first-connection).

## Router and firewall {#router}

Paxon sends a short sign to the remote station every 25 seconds. That keeps the way through your router open, and mostly you
need not do anything else.

![Two computers behind routers, and which address belongs where](drawing:axudp)

If the remote station is to reach you even when your router has forgotten the way, set up a *port forwarding* there: UDP port
10093 to your computer. If the firewall of your computer asks whether Paxon may accept connections, allow it.

## Several remote stations {#several}

Add a device for each one. All may use the same local port; Paxon tells them apart by the address a packet comes from.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **UDP port of the remote station** | where Paxon sends to |
| **Local UDP port** | where Paxon receives; the remote station enters this one |
| **Keepalive interval in seconds (0 = off)** | how often Paxon keeps the way through the router open |

## It does not work? {#trouble}

»Ready«, but nobody answers
:   Here »Ready« only means that Paxon can send. Look at the monitor: if there are only red lines, the remote station has not
    entered you, or with an old address or the wrong port.

»Address … not found«
:   The name is misspelt, or there is no Internet at the moment.

»another device already has the remote station …«
:   Two devices have the same address and the same local port. Remove one.

»Datagrams dropped for a wrong checksum (FCS)«
:   Something arrives at your port that is not AXUDP. Now and then that is harmless.

::: warning
AXUDP checks no password. Paxon only takes packets from the address entered, but addresses can be faked. Only enter remote
stations you know.
:::
