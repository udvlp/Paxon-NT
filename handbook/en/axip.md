AXIP carries AX.25 frames directly in IP packets (protocol 93, RFC 1226), without UDP and without ports. Routers with NAT mostly do not
forward the protocol; [AXUDP](page:axudp) is therefore preferable if the remote station supports it.

## Suitable remote stations {#hardware}

| Software of the remote station | Note |
|---|---|
| (X)NET | also supports AXUDP |
| LinBPQ and BPQ32 | also support AXUDP |
| JNOS | |
| `ax25ipd` on Linux | also supports AXUDP |

This information is based on the descriptions of the programs; not every one has been tried with Paxon NT.

## Requirements {#needs}

- IPv4 addresses of both sides,
- a path without NAT, in your own network or in HAMNET for example,
- the [permission](page:axip#rights) for raw sockets.

## Setting up {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `AXIP`.
2. Enter **Remote station** and **Name**. Only one device per remote station is possible, as it is recognised by its address alone.
3. Click **OK** and then **Apply**.

## Permission {#rights}

| System | Required |
|---|---|
| Linux | `CAP_NET_RAW` for `paxon-core` |
| macOS | root; not available to Paxon, use AXUDP |
| Windows | start with »Run as administrator« and a firewall rule |

Linux:

```
sudo setcap cap_net_raw+ep /usr/bin/paxon-core
```

The capability applies to all users of the computer and has to be set again after every update. Restart Paxon afterwards.

If Paxon runs [from the start of the computer](page:without-window#system-service), `setcap` has no effect. Open
`sudo systemctl edit paxon-core.service` instead, enter these lines and restart with `sudo systemctl restart paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

On Windows AXIP is not possible in this mode, because the account `LocalService` has no administrator rights.

Windows, in a command prompt with administrator rights and with the address of the remote station:

```
netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=192.0.2.20
```

## Troubleshooting {#trouble}

»AXIP needs …«
:   The [permission](page:axip#rights) is missing. Other devices are not affected.

»Another AXIP device already has the remote station …«
:   Two devices have the same remote station.

**Ready**, but nothing is received
:   A router or firewall on the path discards protocol 93. Change to AXUDP if possible.
