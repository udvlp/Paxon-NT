AGWPE is the interface of the AGW Packet Engine, an old program for Windows, and many others have taken it over. Through it Paxon
uses their radio channels, on another computer too.

## Suitable programs {#hardware}

| Program | TCP port |
|---|---|
| AGW Packet Engine and Packet Engine Pro | 8000 |
| SoundModem by UZ7HO | 8000, to be switched on in its settings first |
| Dire Wolf | 8000; the device [Direwolf](page:direwolf) is better |

If a program offers KISS over TCP as well, take [KISS](page:direwolf#hardware). You need AGWPE for those that can only do that.

This device has not been tried with a real AGWPE program yet. Write to us whether it works for you.

## What you need {#needs}

- the program, set up and tried with your radio,
- the computer it runs on, and its TCP port.

## Setting it up in Paxon {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `AGWPE`.
2. Enter the **Host** and the **TCP port**. If the program runs on this computer, `localhost` stays.
3. Under **Radio port of the server**, enter which of its radio channels you mean. The first is 1.
4. Click **OK** and then **Apply**.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Radio port of the server** | the radio channel in the other program. Add a device of its own for each. |
| **User**, **Password** | only if the program demands a login |

You set TXDELAY and channel access there in the program.

::: warning
User and password go through the network unencrypted. Use them only in your own network, and no password you have elsewhere too.
:::

## It does not work? {#trouble}

»The server does not answer (check user and password)«
:   The login is missing or wrong.

»The server has no radio port …«
:   Take a smaller number for **Radio port of the server**.

»This is no AGWPE server (check the TCP port)«
:   Something else is behind the port, often the KISS port 8001.

The device does not get ready
:   Is the program running, and is the interface switched on in it? On another computer its firewall has to let the port in.
