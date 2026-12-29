On a computer without a graphical desktop the core is sufficient. It is operated with the window of another computer. This page describes the
setup on Linux, on a Raspberry Pi at the radio for example.

## Requirements {#needs}

- Linux with systemd, 64 bit (`amd64`, `arm64`) or 32 bit (`i386`, `armhf`).
- Debian from 12 (`armhf` from 13), Raspberry Pi OS from »bookworm« (32 bit from »trixie«), Ubuntu from 22.04 or another distribution
  with glibc from 2.35.
- Access by SSH or console with administrator rights.
- Paxon with its window on a second computer.

## Installing the package {#install}

Download the package `paxon-core` from the [release page](https://github.com/udvlp/Paxon-NT/releases/latest).
`dpkg --print-architecture` names the architecture; Raspberry Pi OS with 64 bit is `arm64`.

| System | Command |
|---|---|
| Debian, Ubuntu, Raspberry Pi OS | `sudo apt install ./paxon-core_<version>_arm64.deb` |
| Fedora | `sudo dnf install ./paxon-core-<version>-1.x86_64.rpm` |
| Arch Linux, Manjaro | `sudo pacman -U paxon-core-<version>-1-x86_64.pkg.tar.zst` |

The package creates the account `paxon` and the data folder `/var/lib/paxon`. The service is not switched on yet.

## Switching the service on {#service}

::: since 4.0.4060
The short way asks for the access for other computers and switches the service on:

```
sudo paxon-core --setup-core
```

Answer the question about the access with `l` for the local network, `r` for the relay or `b` for both. At the end it prints key, access line,
QR code and the address for the laptop; continue there with [Add another computer](page:lan#laptop). If a firewall is active, open the port
named, see [Access from the local network](page:server#network). Running it again changes the access. Devices and PaxNet stay as they are.

The single steps by hand:
:::

```
sudo paxon-core --install-service --system
sudo paxon-core --status
```

The core runs at once and after every start of the system. Your account is added to the group `paxon`; after logging in again, `--status` no
longer needs `sudo`.

## Access from the local network {#network}

1. Open the settings with `sudo paxon-core --edit` and enter address and port:

    ```toml
    [general]
    listen = "0.0.0.0:7040"
    ```

    `0.0.0.0` stands for all networks of the computer, a single address for its network only. Without a port 7040 applies, without `listen`
    only this computer is admitted. The running core takes over a change of the line without a restart, too. After saving, `--edit` checks
    the file and restarts the service.

2. If a firewall is active, open the port: `sudo ufw allow 7040/tcp`.

3. Allow the laptop:

    ```
    sudo paxon-core --system --add-client laptop --qr
    ```

The output contains the key, the access line and the QR code. On the laptop continue with
[Add another computer](page:lan#laptop) and the address of the server.

## Access over the relay {#relay}

```
sudo paxon-core --system --relay wss://relay.paxon.app
sudo paxon-core --system --add-client laptop --qr
```

`listen` and port forwarding are not required for this. The first command prints the relay ID; run it before `--add-client`, so that the
access line contains the relay. `--relay off` switches it off. On privacy see [Over the relay](page:relay#privacy).

## Servers for other programs {#programs}

Without a window, the [KISS and AGWPE servers](page:other-programs) are switched on in the settings file:

```toml
[programs.kiss]
on = true
port = 8001
network = true
allowed = ["192.168.1.20"]
```

`[programs.agwpe]` has the same keys, with port 8000 by default. `network` opens the server for other computers, `allowed` restricts it to
addresses or networks, `radio` to one radio channel by its name from `--check`, and `sent = true` gives the programs the frames sent as well.
`--status` shows the state of the servers.

## Managing access {#clients}

| Command | Effect |
|---|---|
| `sudo paxon-core --system --clients` | lists name, date of admission and last connection |
| `sudo paxon-core --system --remove-client laptop` | blocks the key |
| `sudo paxon-core --system --add-client laptop` | creates a new key, the old one becomes invalid |

`--system` refers to the settings of the service. Without this option the commands apply to the settings of the user logged in.

## Setting up devices {#devices}

Callsigns and devices are set up from the laptop under **Tools › Settings**. `paxon-core --list-devices` lists the serial ports, modems and
sound cards of the server.

The account `paxon` belongs to the groups `dialout` (Arch Linux: `uucp`), `audio` and `plugdev`. If a port requires another group, name it in
`sudo usermod -aG <group> paxon` and restart the service.

## Backup {#backup}

```
sudo paxon-core --system --backup /root/paxon.zip --with-keys
```

`--with-keys` includes passwords and keys in encrypted form and asks for a password. To restore, the service is stopped. There
`--with-keys` refers only to the keys for other computers and the relay; leave it out if the computer does not replace the one backed up:

```
sudo systemctl stop paxon-core
sudo paxon-core --system --restore /root/paxon.zip --with-keys
sudo systemctl start paxon-core
```

## Update {#update}

```
sudo paxon-core --install-update latest
```

The command downloads the packages of the newest version, verifies and installs them and restarts the service. Alternatively the
[laptop updates the other side](page:manage-access#update). The service does not update itself automatically. If the
package is removed, it ends.

::: since 4.0.4061
`paxon-core --self-update` has the running service make the same update and waits until it runs in the new version. This needs no `sudo`; it
is enough that your account belongs to the group `paxon`.
:::

## Log and state {#log}

| Command | Output |
|---|---|
| `paxon-core --status` | state of the devices, machine-readable with `--json`; exit code 0 without a fault, 1 with one, 2 without a running core |
| `journalctl -u paxon-core -f` | continuous log |
| `sudo paxon-core --check --system` | check of the settings without changes |
| `sudo paxon-core --system --diagnosis problem.zip` | diagnosis package without passwords |

All options are in the [reference](page:reference#core).

## Other systems {#other-systems}

| System | Setup |
|---|---|
| Linux without a package | `paxon-core` from the `tar.gz`; AppImage, as the user's service only: `./Paxon-<version>-x86_64.AppImage --core --install-service --user` |
| Linux without systemd | `paxon-core --service --config <file>` run by the init system; an [example for OpenRC](https://github.com/udvlp/Paxon-NT/blob/main/packaging/linux/paxon-core.openrc) is part of the source |
| macOS | `/Applications/Paxon.app/Contents/MacOS/paxon-core --install-service` |
| Windows | option »Set up Paxon Core as a service« in the installer (silent: `/S /SERVICE`); it also creates the firewall rule for private and domain networks |

## Troubleshooting {#trouble}

`the core does not start without its settings`
:   `paxon.toml` cannot be read. The line before names the place. Correct it with `sudo paxon-core --edit`; the service tries to start again
    by itself.

`Permission denied` for `paxon.toml`
:   `sudo chown paxon:paxon /var/lib/paxon/paxon.toml`

The laptop does not reach the server
:   After the start the log contains »listens for other computers on 0.0.0.0:7040«. If the line is missing, `listen` is not set or the port is
    in use. Otherwise a firewall blocks the port.

The laptop reports an unknown key
:   The access was granted without `--system` and therefore does not apply to the service.
