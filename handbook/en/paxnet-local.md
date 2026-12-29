A station without a network protocol of its own, such as a mailbox, is entered as a local neighbour. PaxNet advertises it in the network and
passes connects on to it.

![Connects to DB0XYZ and to the mailbox DB0XYZ-8](drawing:paxnet-mailbox)

## Mailbox with a callsign of its own {#own-call}

The line on the page **Neighbours** names port, callsign and `LOCAL`:

```
1 DB0MBX-8 LOCAL
```

Users reach the mailbox at the prompt with `C DB0MBX-8`. FlexNet neighbours get it as a destination with cost 20. If it uses several SSIDs, the
highest follows: `1 DB0MBX-8 LOCAL 9` covers 8 and 9.

## Mailbox under an SSID of the node {#own-ssid}

A mailbox can also have an SSID from the range of PaxNet:

```
1 DB0XYZ-8 LOCAL
```

- Connects to DB0XYZ-8 go to the mailbox from the whole network; at the prompt `C -8` is enough.
- If it leaves four SABMs unanswered, is silent for 20 seconds or refuses, PaxNet takes the caller at the prompt. Over AXUDP this takes about
  4 seconds. For three minutes further callers go straight there, unless the mailbox is heard again.
- The neighbours get no additional destination, as the SSID already belongs to the node.
- PaxNet must keep at least one SSID for itself.

## Characters of FlexNet {#signs}

::: since 4.0.4062
Instead of `LOCAL` the characters of FlexNet at the end of the line are sufficient, a highest SSID goes before them: `1 DB0MBX-8 9 $`. PaxNet
measures no link time in any of these cases.

| Line | Effect |
|---|---|
| `1 DB0MBX-8 $` | as `1 DB0MBX-8 LOCAL` |
| `1 DB0ABC-9 #` | the same, but only the sysop sees the station in `LINKS`, `DESTINATIONS` and `FIND` |

A station with `#`, such as a service terminal, can still be reached by everyone who knows its callsign. It is advertised to the neighbours;
with `1 DB0ABC-9 LOCAL )` it is not.
:::

::: since 4.0.4063
With `@` PaxNet keeps testing whether the station is there: `1 DB0MBX-8 @`. It sends the station a SABM every three minutes, after a failure
every minute. UA or DM will do as the answer; after UA PaxNet disconnects at once with DISC. `LINKS` shows the link time measured in 1/10 s,
for example `3/-`; it is also the cost of the destination.

- If the station does not answer, no caller waits any more: under an SSID of the node they get the prompt at once, under a callsign of the
  station's own a refusal. The neighbours hear that the destination is gone.
- As soon as PaxNet hears the station again, it repeats the test.
- The mailbox may lock out the callsign of the node, as long as it refuses the connect with DM.
:::

## Link to the mailbox {#link}

| Mailbox | Link |
|---|---|
| on another computer | AXUDP |
| on the same computer | AXUDP over `127.0.0.1` with two different UDP ports |
| behind a TNC | 6PACK or KISS on a serial port |

Leave **Users may connect** set on this link if the mailbox itself connects through PaxNet, for example for store and forward. To the node it
is a user.

## Terminal of the operator {#terminal}

Paxon's own callsigns can be reached over the channel »PaxNet«: a user connects with `C DL1ABC` at the prompt, and the connect appears in the
terminal. No entry is needed for this.

## Troubleshooting {#trouble}

The prompt answers instead of the mailbox
:   The mailbox has not accepted the connect. Check the link with a connect from the terminal, and the port number in the line.

The mailbox cannot connect through PaxNet
:   **Users may connect** is not set for the channel, or **Connections per station** is too low.
