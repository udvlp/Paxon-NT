PaxNet is the node in Paxon. It connects several radio channels and IP links: stations connect to it, name their destination at the prompt
and are passed through to it. With neighbouring nodes it exchanges destinations over FlexNet and NET/ROM.

PaxNet is not needed for operation as a terminal. It is switched off until you set it up.

![Users, neighbours and the own terminal at PaxNet](drawing:paxnet)

## Functions {#functions}

| Area | Functions |
|---|---|
| Users | prompt with the commands of FlexNet, connects over all channels, search for stations, convers |
| Transit | connects through the node, a connection of its own for each hop; UI frames are repeated |
| FlexNet | link time measurement, destinations, route queries, header compression, neighbours find each other |
| NET/ROM | `NODES`, circuits, INP3 |
| Radio channel | DAMA master, several channels on one transmitter |
| Operation | beacons, block list, maintenance by the sysop over the air, short restart without losing connections |

An IP router is not included. An existing mailbox can be [attached](page:paxnet-local).

::: since 4.0.4069
PaxNet also has a [mailbox of its own](page:paxnet-mailbox) for messages at the node, without store and forward.
:::

## Channels {#channels}

PaxNet works on all devices on which Paxon itself runs layer 2: AXUDP, AXIP, IPKISS, 6PACK, KISS serial and over TCP, SRP, AATiS modems,
TNC7multi, PR430, AGWPE and soundmodem. Host mode TNCs and `PC/FlexNet` run layer 2 in the device and are not suitable for links to
neighbours.

::: since 4.0.4066
As [access](page:paxnet-ports#access) for users PaxNet also uses host mode TNCs and `PC/FlexNet`.
:::

## Tested counterparts {#tested}

| Software | Tested |
|---|---|
| (X)NET 1.39 | FlexNet, NET/ROM, INP3, convers, as slave of the DAMA master |
| LinBPQ 6.0.26 | NET/ROM, INP3; FlexNet with the FlexNet extension |
| FlexNet32 3.3g | FlexNet over AXUDP |
| conversd-saupp 1.70a | convers over TCP |

## Mode of operation {#mode}

The node runs in the core, one per core. With PaxNet switched on, the core goes on running after the last window is closed, until you log
out of the computer. For permanent operation use the [service](page:without-window#system-service), also on a
[computer without a desktop](page:paxnet-headless).

## Licence {#licence}

A node on the air is an automatically operating station. Depending on the country it needs a callsign of its own or a special licence, in
Germany from the Bundesnetzagentur. Settle this before PaxNet transmits on a radio channel. To get to know it, an AXUDP link is
sufficient.

## Pages of this part {#pages}

| Task | Page |
|---|---|
| Put a node into operation | [Setting up PaxNet](page:paxnet-setup) |
| Use a node | [Commands at the prompt](page:paxnet-visitor), [Convers](page:convers) |
| Link it with other nodes | [Neighbours](page:paxnet-neighbours), [Convers partners](page:convers-partners) |
| Adapt radio channels | [Channels and port numbers](page:paxnet-ports) |
| Run a mailbox | [Built-in mailbox](page:paxnet-mailbox) |
| Attach a mailbox | [Mailbox at the node](page:paxnet-local) |
| Maintain it over the air | [Sysop](page:paxnet-sysop) |
| Monitor, block, send beacons | [Operation](page:paxnet-operation) |
