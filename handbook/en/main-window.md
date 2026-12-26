The window of Paxon has eight areas. The picture shows them during a connection with the digipeater `DB0XYZ`; the numbers
belong to the list below it.

![The main window during a connection with DB0XYZ](scene:main-connected#marks)

1. *Menu bar*: everything Paxon can do.
2. *Your computer and your devices*: at the right the name of the computer Paxon works on, next to it the antenna with
   the state of your devices.
3. *Toolbar*: the commands used most, as buttons.
4. *Console*: what the other station writes, and what you have written to it.
5. *Input area*: this is where you write.
6. *Channel bar*: your connections, one on each channel.
7. *Monitor*: everything sent and heard on your devices.
8. *Status bar*: how the selected connection is doing.

The borders between console, input area and monitor can be moved with the mouse.

## Console {#console}

Each channel has a console of its own. The colours tell whose text it is:

| Colour | Meaning |
|---|---|
| Blue | text of the other station |
| Red | your text |
| Black | messages like “Connected to DB0XYZ” |

The green dot at the edge marks the beginning of a connection. Use the scroll bar or the mouse wheel to read back. If the
font is too small, `Ctrl` and `+` makes it larger, `Ctrl` and `-` smaller, and `Ctrl` and `0` sets it back.

## Input area {#input}

`Enter` sends the line the cursor is in. What has been sent stays there: move the cursor back and press `Enter` again, and
the line goes out once more. `Ctrl` and `Enter` adds a new line without sending; that way you write a text ahead.

## Channels {#channels}

A channel is a place for one connection. You can have several at the same time and switch between them with a click or
with the keys `F1` to `F10`. The symbol in front of the callsign shows the state:

- a grey sheet: the channel is free,
- a white sheet: connected, everything read,
- a yellow sheet: something has come in here that you have not seen yet.

You set the number of channels under **Tools › Settings › General**.

## Monitor {#monitor}

The monitor shows every packet, those of other stations too: sent ones red, heard ones blue, their content green. A line
like

```
[000: DB0XYZ > DL1ABC I23+]
```

means: on the first device (`000`), `DB0XYZ` sends `DL1ABC` a packet with text (`I`). To begin with, it is enough to look
at the callsigns. If there are no blue lines at all, you hear nobody.

`F12` or a click on **Monitor** in the channel bar shows the monitor in full size, with the list of the stations heard.

## Status bar {#status}

From left to right:

| Field | Meaning |
|---|---|
| **Connected** | the state of the channel, else **Disconnected**, **Connecting...** or **Disconnecting...** |
| empty | the file being sent, received or logged |
| `DL1ABC` | your callsign on this channel |
| `DB0XYZ` | the other station |
| **Node** | what kind of station it is, once Paxon has recognised it |
| `T0` | how often the last packet was repeated |
| `U0` | how many packets are not acknowledged yet |
| `F3` | how long Paxon waits for an acknowledgement, in seconds |
| `M7` | how many packets may be under way without one |
| empty | special states of the connection, for example `busy` |

If `T` and `U` rise and do not fall again, the radio path is poor. With `T0` and `U0`, everything has arrived.

## At the right of the menu bar {#computer}

This is where the name of your computer stands, with “local” after it. As long as you use Paxon on this computer only,
that is all you need to know about it.

The antenna next to it has a green dot when all devices are ready, and a red one when one of them is not. A click on it
opens your devices.

::: more
Working from the laptop with the Paxon next to the radio: [In the local network](page:lan).
:::
