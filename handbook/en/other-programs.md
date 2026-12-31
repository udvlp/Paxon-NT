Only one program at a time can open a TNC or sound card. Paxon therefore makes its radio channels available to other programs through a KISS
and an AGWPE server, for an APRS map for example.

::: since 4.0.4071
Scripts and AI agents have an interface of their own, see [Scripts and AI agents](page:scripts).
:::

## Switching on {#switch-on}

1. Click the computer name at the right of the menu bar and choose **Reachable from other computers**.
2. On the page **KISS server**, enable **Switch on the KISS server**.
3. Click **Apply**. The address of the server is shown below.
4. In the other program, choose *KISS over TCP* (also *TCPKISS* or *Network KISS*) with the address `127.0.0.1` and the port `8001`.

![The page »KISS server« with a program connected](scene:kiss-server)

The page lists the programs connected. The frames they send appear in the [monitor](page:monitor).

## KISS or AGWPE {#which}

| Page | Use |
|---|---|
| **KISS server** | programs that address a KISS TNC over TCP; layer 2 is in the program |
| **AGWPE server** | programs for the AGW Packet Engine; in addition connections through layer 2 of Paxon, and monitor data |

Both servers can run at the same time. Port 8001 is usual for KISS and 8000 for AGWPE. Both are suitable for APRS.

::: since 4.0.4065
If a program sends with ACKMODE over KISS, Paxon confirms each frame once it has been sent.
:::

## Connections {#connections}

Through the AGWPE server a program can set up connections and accept them under the callsign it registers. Give it an SSID Paxon does not
use: connections to callsigns of Paxon always go to Paxon. If two programs register the same callsign, the first one gets it.

These connections take no channel in Paxon. The page **AGWPE server** shows them with the program concerned. If the program ends, Paxon
ends its connections.

Programs with a layer 2 of their own can run connections over KISS too, but not through host mode TNCs and FlexNet.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Only programs on this computer** | local access only |
| **Also programs in the local network** | access from other computers through the address of this one |
| **Only these addresses** | restricts access to addresses or networks, separated by commas, for example `192.168.1.0/24`; empty: all |
| **Channel** | one radio channel or **All channels**; the program then selects by port number, the list below shows the assignment |
| **Programs also get what Paxon and other programs send** | without the check mark they get received frames only |

::: warning
KISS and AGWPE have no effective authentication. Whoever reaches the port can transmit with your radios. Open it in trusted networks only,
if possible for single addresses, and do not forward it from the Internet.
:::

## Troubleshooting {#trouble}

»Does not run yet«
:   The port is in use, often by Dire Wolf on 8001. Choose another one, in the program too.

»A device of Paxon already connects to port 8001 of this computer«
:   Dire Wolf is set up as a [device](page:devices) and listens on this port itself. Choose another one for the server, 8002 for example.

The program receives nothing
:   Check that the page shows it as connected, and compare the port number. Some programs count from 0, others from 1.

The program does not transmit
:   The radio channel has to be ready in Paxon. If the frame appears in the monitor, Paxon has sent it.

The program does not connect to a station
:   Connections through layer 2 of Paxon require the **AGWPE server**. Check the port number, and in the monitor whether `SABM` is sent and
    answered.

The program cannot be reached
:   It has to register its callsign, and this must not be entered in Paxon.

Through a host mode TNC or FlexNet the program only receives
:   These devices only take UI frames with text, as with APRS, and connections through the **AGWPE server**.

A radio channel is missing in the list
:   Radio channels of host mode TNCs and FlexNet appear only while the device runs.
