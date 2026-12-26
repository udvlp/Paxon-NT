AXIP sends the packets through the network as a protocol of its own with the number 93, without UDP and without ports. Most
routers at home do not let that through. Take it only if the remote station cannot do [AXUDP](page:axudp).

## Suitable remote stations {#hardware}

| Program of the remote station | Note |
|---|---|
| (X)NET | can do AXUDP too |
| LinBPQ and BPQ32 | can do AXUDP too |
| JNOS | |
| `ax25ipd` on Linux | can do AXUDP too |

These are examples from the descriptions of the programs; not every one of them has been tried with Paxon NT.

## What you need {#needs}

- the address of the remote station; it needs yours,
- a way without a router in between that translates addresses, in your own network or in HAMNET for example,
- a special [right](page:axip#rights) on your computer.

## Setting it up in Paxon {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `AXIP`.
2. Enter the **Remote station** and a **Name**. Each remote station can have only one device.
3. Click **OK** and then **Apply**.

## The right for AXIP {#rights}

AXIP goes past the ordinary network of the operating system. Paxon needs a special right for that:

| System | What to do |
|---|---|
| Linux | Give `paxon-core` the right, with the command below. |
| Windows | Start Paxon with the right mouse button through »Run as administrator«. |
| macOS | It needs root rights, which Paxon does not have there. Take AXUDP. |

On Windows the firewall has to let the packets in as well. Enter in a command prompt as administrator, with the address of your
remote station:

```
netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=192.0.2.20
```

On Linux:

```
sudo setcap cap_net_raw+ep /usr/bin/paxon-core
```

The command applies to all users of the computer, and you have to repeat it after every new version. Quit Paxon afterwards and
start it again.

## It does not work? {#trouble}

»AXIP needs …«
:   The [right](page:axip#rights) is missing. All other devices run all the same.

»Another AXIP device already has the remote station …«
:   Without ports Paxon cannot tell two devices to the same address apart. Remove one.

The device is ready, but nothing arrives
:   A router or a firewall on the way throws protocol 93 away. Ask your remote station for AXUDP.
