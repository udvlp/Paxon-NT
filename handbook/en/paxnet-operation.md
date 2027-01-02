This page covers monitoring, beacons, blocking and restarts of the node.

## PaxNet status {#status}

**View › PaxNet Status** shows the running node, also that of another computer.

![The neighbours in the window PaxNet Status](scene:paxnet-status)

| Page | Content | Action |
|---|---|---|
| **Neighbours** | state, time in both directions, cost, number of destinations | **Set up anew** resets the link |
| **Destinations** | all reachable nodes and stations with cost and neighbour | **Search** filters by callsign or alias |
| **Connections** | users at the prompt and connections passed through | **Disconnect** ends a connection |

Costs of FlexNet and INP3 are times in 1/10 s, smaller is better. NET/ROM shows the quality with `Q`, larger is better.

::: since 4.0.4069
With the [mailbox](page:paxnet-mailbox) switched on, the line above the pages gives the number of its messages, of the unread ones, and its size.
:::

## Beacons {#beacons}

Beacons of the node are found under **Connection › Beacon**: select the callsign of PaxNet for them. They rest while PaxNet is switched off.
Text, interval and variables are described in [Beacon and APRS](page:beacon-aprs).

Over the air the sysop edits them with `WRITE B`, each line `minutes port destination [digipeaters] :text`:

```
30 1 QST :PaxNet DB0XYZ, JO40AA
```

`*` instead of the port number sends on all channels of the node. `BEACONS` shows the list to every user.

## Block list {#blocked}

The page **Blocked** under **Tools › PaxNet** has lines of the form `[port:]pattern [connections]`:

| Line | Effect |
|---|---|
| `DL1ABC` | blocked, all SSIDs, all ports |
| `1:DL1ABC` | blocked on port 1 |
| `2:DL* 3` | three connections per station at most on port 2 |
| `N0CALL*` | all callsigns with this beginning |

The callsign is given without SSID. The first matching line applies. Neighbours that are entered are not affected.

## Restart {#restart}

When it ends, PaxNet saves neighbours, users and connections passed through, and resumes them after the start if no more than 15 minutes
have passed. The stations notice only a pause. This also applies to updates.

Convers links over TCP are set up again, the others after an update only if the version PaxNet reports in the convers changes (`pax-4.0`,
without the last number). Only this way do the partners learn the new one. After a crash or power failure all connections are lost.

## Log {#log}

`paxon-core.log` in the data folder records state changes of ports and neighbours, logins and changes of the sysop. On Linux with
systemd it is in the journal as well.

## Backup {#backup}

The settings of PaxNet are part of the [backup](page:backup). The sysop password is only contained if passwords are included.

## Troubleshooting {#trouble}

The node does not go on running after the logout
:   Paxon ends with the session. Permanent operation needs the [service](page:without-window#system-service).

**PaxNet Status** is missing from the menu
:   PaxNet is switched off.

A user blocks the channel
:   Disconnect the user under **Connections** and add a limit to the block list.
