A TNC or a sound card always belongs to one program only. If you want to use another one beside Paxon, a map for APRS for
example, let it work through Paxon: Paxon keeps the device, and the other program receives and sends along.

## Switching it on {#switch-on}

1. At the right end of the menu bar, click the name of the computer and choose **Reachable from other computers**.
2. Open the page **KISS server** and tick **Switch on the KISS server**.
3. Click **Apply**. Below it you now see at which address the server runs.
4. In the other program, choose *KISS over TCP* as the connection (often called *TCPKISS* or *Network KISS*) and enter
   `127.0.0.1` as the address and `8001` as the port.

![The page »KISS server« with a program connected](scene:kiss-server)

As soon as the program connects, the page shows it. What it sends you see in the [monitor](page:monitor) of Paxon.

## KISS or AGWPE? {#which}

| Page | For programs that |
|---|---|
| **KISS server** | talk to a TNC in KISS mode over the network; almost all can do that |
| **AGWPE server** | work with the AGW Packet Engine; they can also connect to stations and read the monitor |

You can switch on both at once, each needs a port of its own. Usual are 8001 for KISS and 8000 for AGWPE.

For APRS both will do: the programs receive and send single packets.

## Connections {#connections}

Through the AGWPE server a program also connects to a mailbox or a digipeater, and other stations can call it. It uses the
callsign you enter in the program. Give it one of its own, with another SSID than Paxon: calls to a callsign of Paxon always
go to Paxon. If two programs want the same callsign, the first one has it.

These connections take no channel in Paxon. The page **AGWPE server** shows them behind the program, and you can read them
in the [monitor](page:monitor). If the program ends, Paxon ends its connections.

A program that makes its connections by itself can also do so over KISS, but not over a TNC in hostmode or FlexNet.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Only programs on this computer** | No other computer gets at it. |
| **Also programs in the local network** | Programs on other computers as well; they need the address of this computer in place of `127.0.0.1`. |
| **Only these addresses** | Of the programs in the network only those at these addresses, separated by commas. `192.168.1.0/24` is a whole network. Empty: all. |
| **Channel** | One radio channel, or **All channels**: then the program chooses the channel by its number. The list below names them. |
| **Programs also get what Paxon and other programs send** | Without the tick they only get what comes in over the air. |

::: warning
Neither KISS nor AGWPE knows a password. Whoever reaches the port can send with your radios. Open it only in a network you
trust, best only for the addresses you need, and never forward it in the router for the Internet.
:::

## It does not work? {#trouble}

»Does not run yet«
:   Another program already uses the port, often Dire Wolf with 8001. Give another one, here and in the program.

»A device of Paxon already connects to port 8001 of this computer«
:   You use Dire Wolf as a [device](page:devices), and there Dire Wolf itself listens. Take another port for the server,
    8002 for example.

The program receives nothing
:   Does the page show it as connected? Then compare the number of the channel. Some programs count from 0, others from 1.

The program does not send
:   The channel has to be ready in Paxon. Look at the monitor: if the packet is there, Paxon has sent it.

The program cannot connect to a station
:   Does it use the **AGWPE server**, and has the channel the right number? In the monitor you see whether Paxon calls the
    station and whether it answers.

Nobody can reach the program
:   It has to register its callsign when it starts, and Paxon must not have the same one.

The program receives over a TNC in hostmode or FlexNet, but does not send
:   These devices take only UI packets with text from it, as APRS sends them, and connections through the
    **AGWPE server**.

A channel is missing in the list
:   The channels of a TNC in hostmode and of FlexNet are there only while the device runs.
