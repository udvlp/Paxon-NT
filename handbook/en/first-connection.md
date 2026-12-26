On this page you call a digipeater, read its greeting, give it a command and disconnect again. It takes five minutes. In
the example you are `DL1ABC` and the digipeater is `DB0XYZ`; put in your own callsign and a digipeater you can hear.

## Before you start {#before}

Two things have to be set up:

- your callsign under **Tools › Settings › General**,
- a link to your radio or to the network under **Tools › Settings › Devices**.

The antenna symbol at the right end of the menu bar shows whether the device is ready. With a green dot you can start.
If the dot is red, hold the mouse over it: the hint names the device and the reason.

## Connect {#connect}

1. In the bar below the input area, click a free channel, best the first one.
2. Choose **Connection › Connect** or the button **Connect** on the toolbar.
3. Enter the callsign under **Station**: `DB0XYZ`. Upper or lower case does not matter.
4. Check that **Own callsign** shows yours.
5. Under **Channels**, choose what you call on. With a single device it is already selected.
6. Click **OK**.

![The dialog »Connect« with the station DB0XYZ](scene:connect)

At the left of the status bar it now says **Connecting...**. Your computer transmits, the digipeater answers, and the
console shows:

```
DL1ABC: Connected to DB0XYZ
```

The greeting of the digipeater usually follows at once. That is your first connection.

::: tip
If you hear the digipeater only through another one, write the other one after it: `DB0XYZ DB0ABC` calls `DB0XYZ`
through `DB0ABC`.
:::

## Give a command {#command}

At the end of its greeting the digipeater waits for you, often with a sign like `=>`.

1. Click into the input area, the narrow field below the console.
2. Type `h` and press `Enter`. Many digipeaters answer with their commands.
3. Read the answer, then try `mh`: on many of them that is the list of the stations heard last.

![Connected with DB0XYZ, the command mh and its answer](scene:main-connected)

What you send is red in the console, what the other station sends is blue. Which commands there are is up to the
digipeater, not to Paxon.

On the air an answer may take a while: everybody on the frequency shares the same channel. In the monitor at the bottom
you can watch what is sent and heard.

## Disconnect {#disconnect}

Choose **Connection › Disconnect** or the button **Disconnect**. The console then says:

```
DL1ABC: Disconnected from DB0XYZ
```

Many digipeaters also have a command for it, mostly `q`. The text you have read stays in the console.

## Nothing happens? {#trouble}

**Connecting...** stays for a long time, then the console says »Link failure«
:   Nobody answered. Paxon has tried ten times. Check the frequency, the callsign and whether your radio goes to transmit at
    all when you connect.

The transmitter comes on, but nobody answers
:   Mostly the audio is too loud or too quiet, or the transmitter needs longer to come up. Look at the monitor to see
    whether you hear the digipeater: if there is never a blue line, reception is the problem.

The console says »Busy«
:   The digipeater has heard you and refused. It takes no connection at the moment; try again later.

There is nothing to choose under **Channels**
:   No device is ready. Click the antenna symbol at the right end of the menu bar, it opens the page **Devices**.

**Set UI destination** opens instead of **Connect**
:   The monitor is selected. Click a free channel first.
