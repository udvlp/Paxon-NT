This kind of device connects Paxon by KISS over TCP to Dire Wolf or another software modem, on this or another computer. Layer 2 runs in
Paxon.

::: since 4.0.4070
The kind of device is called `KISS over TCP`; up to version 4.0.4069 it was `Direwolf`.
:::

Dire Wolf is not needed just to use a sound card; Paxon has a [soundmodem](page:soundmodem) of its own for that.

## Suitable programs {#hardware}

| Program | TCP port |
|---|---|
| Dire Wolf | 8001 |
| SoundModem by UZ7HO | 8100, to be enabled in its settings |
| QtSoundModem | according to its settings |
| `ser2net` with a KISS TNC | according to its configuration |

The kind of device was developed for Dire Wolf. It has not been tried with the programs themselves yet.

## Requirements {#needs}

- a configured software modem,
- address and TCP port of its KISS server.

## Setting up {#setup}

![The properties of a device for KISS over TCP](scene:direwolf)

1. Choose **Tools › Settings › Devices**, click **Add** and choose `KISS over TCP`.
2. Enter the address or name under **Host**; `localhost` stands for your own computer.
3. **KISS port** selects the radio channel of the program, starting with 0.
4. Click **OK** and then **Apply**.

From Dire Wolf 1.7 on, the status names its version. If the server cannot be reached, Paxon tries again every five seconds.

## Starting Dire Wolf automatically {#start}

1. Enable **Start Direwolf if it is not running on this computer**.
2. Under **Program**, enter the full path if `direwolf` is not in the search path.
3. Under **Configuration file**, name the `direwolf.conf`.

On Windows, Dire Wolf runs in a console window of its own. It goes on running after Paxon has ended. After a crash Paxon restarts it, at
most once a minute.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Send parameters to TNC** | transfers TXDELAY, persistence and slot time; without the check mark the values of `direwolf.conf` apply |
| **TXDELAY** | time after keying in units of 10 ms; 30 is 300 ms |

## Troubleshooting {#trouble}

The device does not become ready
:   Check that the program is running and the port is right; for Dire Wolf it is in `direwolf.conf` under `KISSPORT`. On another computer
    the firewall has to admit it.

Dire Wolf does not start
:   Check the program path and start Dire Wolf with the same configuration file in a terminal to see the error message.

The transmitter is not keyed
:   Dire Wolf controls the PTT; check the line `PTT` in `direwolf.conf`.
