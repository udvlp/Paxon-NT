Through the TCP protocol of the AGW Packet Engine, Paxon uses the radio channels of other programs. Complete AX.25 frames are exchanged;
layer 2 runs in Paxon.

## Suitable programs {#hardware}

| Program | TCP port |
|---|---|
| AGW Packet Engine and Packet Engine Pro | 8000 |
| SoundModem by UZ7HO | 8000, to be enabled in its settings |
| Dire Wolf | 8000; the kind of device [KISS over TCP](page:direwolf) is preferable |

If a program offers KISS over TCP as well, [KISS](page:direwolf#hardware) is preferable.

This kind of device has not been tried with a real AGWPE server yet; feedback is welcome.

## Requirements {#needs}

- a configured program with an AGWPE server,
- its address and TCP port.

## Setting up {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `AGWPE`.
2. Enter **Host** and **TCP port**; `localhost` stands for your own computer.
3. Under **Radio port of the server**, choose the radio channel, starting with 1.
4. Click **OK** and then **Apply**.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Radio port of the server** | radio channel in the other program; one device per channel |
| **User**, **Password** | only if the server requires a login |

TXDELAY and channel access are set in the other program.

::: warning
User and password are transmitted unencrypted. Use them in trusted networks only, and not for other accounts.
:::

## Troubleshooting {#trouble}

»The server does not answer (check user and password)«
:   The login is missing or was refused.

»The server has no radio port …«
:   **Radio port of the server** is higher than the number of its channels.

»This is no AGWPE server (check the TCP port)«
:   Another program answers at the port, often the KISS server on 8001.

The device does not become ready
:   Paxon tries again every 5 seconds, the status names the reason. Check that the program is running and its AGWPE server is enabled. On
    another computer the firewall has to admit the port.
