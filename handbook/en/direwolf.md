Dire Wolf is a program that makes a modem of the sound card. If you have it running already, for APRS perhaps, Paxon connects
to it, on another computer too.

If you only want to use a sound card, you need no second program: Paxon has a [soundmodem](page:soundmodem) itself.

## Suitable programs {#hardware}

This device speaks KISS over TCP. Others can do that as well:

| Program | TCP port |
|---|---|
| Dire Wolf | 8001 |
| SoundModem by UZ7HO | 8100, to be switched on in its settings first |
| QtSoundModem | is in its settings |
| `ser2net` with a KISS TNC on another computer | the one you choose there |

It is made for Dire Wolf. It has not been tried with a real Dire Wolf or the others yet.

## What you need {#needs}

- the program, set up and tried with your radio,
- the address or name of the computer it runs on, and its TCP port.

## Setting it up in Paxon {#setup}

![The properties of a Direwolf device](scene:direwolf)

1. Choose **Tools › Settings › Devices**, click **Add** and choose `Direwolf`.
2. If Dire Wolf runs on this computer, leave `localhost` under **Host**. Otherwise enter the address or name.
3. If Dire Wolf has several radio channels, choose the channel with **KISS port**: 0 is the first.
4. Click **OK** and then **Apply**.

The status becomes **Ready** and names the version of Dire Wolf from 1.7 on. While Dire Wolf is not running, Paxon tries again
every five seconds.

## Letting Paxon start Dire Wolf {#start}

1. Set the check mark at **Start Direwolf if it is not running on this computer**.
2. Leave **Program** at `direwolf` if your system finds it by that name. Otherwise enter the whole path.
3. Under **Configuration file**, name your `direwolf.conf`.

On Windows Dire Wolf gets a console window of its own. It goes on running when you quit Paxon. If it crashes, Paxon starts it
again, at most once a minute.

## Settings {#settings}

| Setting | Meaning |
|---|---|
| **Send parameters to TNC** | Without the check mark TXDELAY and the other times of `direwolf.conf` apply, with it those from here. |
| **TXDELAY** | the time to wait after switching the transmitter on, 30 is 300 milliseconds |

## It does not work? {#trouble}

The device does not get ready
:   Is the program running, and is the port right? With Dire Wolf it is in `direwolf.conf` after `KISSPORT`. On another computer
    its firewall has to let the port in.

Dire Wolf does not start
:   Enter the whole path of the program. Start it once by hand with the same configuration file; then you see what it is missing.

I hear others, but my transmitter does not come on
:   Dire Wolf switches the transmitter. Check the line `PTT` in `direwolf.conf`.
