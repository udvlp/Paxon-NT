The main window during a connection with `DB0XYZ`:

![The main window during a connection with DB0XYZ](scene:main-connected#marks)

1. *Menu bar*
2. *Computer and devices*: the computer Paxon works on, next to it the antenna symbol with the state of the devices
3. *Toolbar*
4. *Console* of the selected channel
5. *Input area*
6. *Channel bar*
7. *Monitor*: sent and received frames of all radio channels
8. *Status bar*: state of the selected connection

The division between console, input area and monitor can be changed with the mouse.

## Console {#console}

Every channel has a console of its own.

| Colour | Meaning |
|---|---|
| Blue | received text |
| Red | sent text |
| Black | status messages like »Connected to DB0XYZ« |

A green dot at the edge marks the beginning of a connection. `Ctrl` and `+` or `-` change the font size, `Ctrl` and `0` resets it.

## Input area {#input}

`Enter` sends the line the cursor is in. Sent lines stay and can be sent again with `Enter`. `Ctrl` and `Enter` inserts a line without
sending.

## Channel bar {#channels}

Every channel holds one connection. Switch with the mouse or with `F1` to `F10`. The symbol shows the state:

- grey sheet: free,
- white sheet: connected, no unread text,
- yellow sheet: unread text.

The number of channels is under **Tools › Settings › General**.

## Monitor {#monitor}

The monitor shows sent frames in red, received ones in blue and their content in green:

```
[000: DB0XYZ > DL1ABC I23+]
```

Here `DB0XYZ` sends `DL1ABC` an I frame with N(R) = 2, N(S) = 3 and the poll bit set on the first radio channel. The complete notation
is under [Monitor](page:monitor#line).

`F12` or **Monitor** in the channel bar shows it in full size, together with the stations heard.

## Status bar {#status}

From left to right:

| Field | Meaning |
|---|---|
| **Connected** | state of the channel, else **Disconnected**, **Connecting...** or **Disconnecting...** |
| empty | running transfer or log |
| `DL1ABC` | own callsign on this channel |
| `DB0XYZ` | remote station |
| **Node** | type of station recognised |
| `T0` | consecutive tries without an answer |
| `U0` | unacknowledged frames |
| `F3` | T1 (FRACK) in seconds |
| `M7` | maxframe |
| empty | states like `busy`, `rbusy`, `reject` or `polling` |

If `T` rises while `U` does not fall, the acknowledgements of the remote station are missing. The course over time is in the
[link inspector](page:ax25#inspector).

## Computer and devices {#computer}

The name at the right of the menu bar is the computer Paxon works on; »local« stands for your own. The antenna symbol has a green dot
when all devices are ready, otherwise a red one. A click opens the list of devices.

::: more
Operating from another computer: [Division between two computers](page:remote-overview).
:::
