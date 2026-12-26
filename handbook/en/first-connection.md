This page shows a complete sequence: connecting to a digipeater, a command, disconnecting. In the example, `DL1ABC` calls the
digipeater `DB0XYZ`.

## Requirements {#before}

- a callsign of your own under **Tools › Settings › General**,
- a working device under **Tools › Settings › Devices**.

The antenna symbol at the right of the menu bar has a green dot when all devices are ready. With a red dot, the tooltip names the
device concerned and the cause.

## Connecting {#connect}

1. Select a free channel in the channel bar.
2. Choose **Connection › Connect** or **Connect** on the toolbar.
3. Enter the callsign under **Station**: `DB0XYZ`.
4. Choose callsign and SSID under **Own callsign**.
5. Choose the radio channel under **Channels**.
6. Click **OK**.

![The dialog »Connect« with the station DB0XYZ](scene:connect)

Paxon sends `SABM`, the status bar shows **Connecting...**. With the `UA` of the remote station the connection is up:

```
DL1ABC: Connected to DB0XYZ
```

::: tip
Digipeaters for the path follow the destination: `DB0XYZ DB0ABC` calls `DB0XYZ` through `DB0ABC`, see
[Station and path](page:connecting#path).
:::

## Commands to the remote station {#command}

Input is sent with `Enter` from the input area below the console. The command set depends on the software of the remote station; on
most digipeaters `h` gives an overview and `mh` the stations heard last.

![Connected with DB0XYZ, the command mh and its answer](scene:main-connected)

Sent text is red in the console, received text blue. The frames behind it, with acknowledgements and repeats, are in the
[monitor](page:monitor).

## Disconnecting {#disconnect}

**Connection › Disconnect** or **Disconnect** on the toolbar sends `DISC`. After the confirmation the console reports:

```
DL1ABC: Disconnected from DB0XYZ
```

Most digipeaters also disconnect on the command `q`. The text remains in the console.

## Troubleshooting {#trouble}

»Link failure« after a long **Connecting...**
:   No `SABM` was answered; ten tries are preset. Check frequency, shift, data rate, callsign with SSID, and the PTT.

The transmitter is keyed, but there is no answer
:   Check in the monitor whether you decode the remote station at all. If so, the cause is mostly the transmitted signal:
    overdeviation, too little deviation or too short a TXDELAY.

»Busy«
:   The remote station refused the `SABM` with `DM`, because no channel is free or the SSID is not served, for example.

No radio channel under **Channels**
:   No device is ready. A click on the antenna symbol opens the page **Devices**.

**Set UI destination** opens instead of **Connect**
:   The monitor is selected in the channel bar. Switch to a free channel.
