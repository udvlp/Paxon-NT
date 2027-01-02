A partner is the convers server of another node. Over the link both servers exchange users, topics and the texts of all channels.

![Three linked servers and a second way that would close a loop](drawing:convers)

## Entering partners {#add}

Agree on the link with the operator of the other side and enter it under **Tools › PaxNet** on the page **Convers**, one line per partner:

![Two partners, one over AX.25 and one over TCP](scene:convers-partners)

| Line | Link |
|---|---|
| `DB0ABC` | over AX.25, PaxNet selects the route as for a connect |
| `2:DB0NET DB0DIG` | on port 2 through the digipeater DB0DIG |
| `convers.example.org:3600` | over TCP; 3600 without a port |

The sysop can also enter partners in the convers: `/links + 2:DB0ABC` and `/links - DB0ABC`.

## Callsign of the link {#call}

Between direct neighbours the connection for FlexNet or NET/ROM already exists. The convers needs a second pair of callsigns: PaxNet uses the
highest free SSID of its range. **SSID from** and **to** must therefore cover at least two SSIDs. The other side sees the connect from this
callsign.

## Other side {#other-side}

| Software | Entry |
|---|---|
| PaxNet | DB0XYZ as partner; both sides call, the second link is dropped |
| (X)NET | DB0XYZ as a link in the convers server; tested over AX.25 in both directions |
| conversd | server `db0xyz` as a permitted link; tested over TCP |

Over TCP PaxNet always sets up the connection and accepts none itself. Two nodes with PaxNet therefore link over AX.25, for example on an AXUDP
link. The name of the server is the callsign in lower case.

## Structure of the network {#topology}

There may be only one way between two servers. If PaxNet detects a loop, it ends the link and tries it again only after 30 minutes. A fallback
way can therefore not be entered in parallel; change the line when a link fails.

## Behaviour {#behaviour}

- PaxNet calls a partner 15 seconds after the start; with AX.25 one of the two sides waits 75 seconds so that the connects do not cross.
- After a failure the next attempt follows after 75 seconds; the interval doubles up to one hour.
- Partners are admitted regardless of **Users may connect**.
- Links over TCP are set up again after a restart.

## Troubleshooting {#trouble}

`/links` shows the state of the links, and to the sysop the partners without a link as well.

The link does not come up
:   Check the route with a connect from the prompt to the partner. Over TCP the other side may reject an unknown server.

The partner appears as a user at the prompt
:   The entry is missing on one side.

No link to a direct neighbour
:   PaxNet has only one SSID, or all others are taken by `LOCAL`.

The link ends after a short time, then a pause of 30 minutes
:   There is a second way to the same server. `/hosts db0abc` shows it.
