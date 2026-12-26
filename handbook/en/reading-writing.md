Functions of console and input area, logging, text macros and character sets.

## Sending {#input}

`Enter` sends the line the cursor is in. Sent lines stay in the input area and can be sent again.

- `Ctrl` and `Enter`: new line without sending.
- `Ctrl`, `Shift` and `Enter`: send the line without the final CR.
- `^` and a letter: control character, for example `^Z` (0x1A), the end of message in many mailboxes.

Lines pasted from the clipboard are only sent with `Enter`.

## Scrolling back {#scroll}

Mouse wheel, scroll bar and `Page Up` scroll in the console. New text does not move the view meanwhile. `F11` jumps to the end and into
the input area; `Tab` and `Shift` and `Tab` switch between the areas.

![Console, input area and monitor](scene:main-connected)

## Finding and copying {#find}

**Edit › Find** (`Ctrl` and `F`) searches the active area, `Ctrl` and `G` jumps to the next match. `Ctrl` and `C` copies selected text.
**Edit › Clear output window** empties the console of the channel after a confirmation.

## Logging to a file {#save}

**File › Save** writes all text of the channel from this moment on to a file, until **Save** is chosen again. The status bar shows the
file name. An existing file can be appended to.

If text is selected, the command saves only the selection.

## Text macros {#macros}

Ten texts can be assigned to keys, under **Tools › Settings › Texts** from »Text macro 1 (Ctrl+1)« on.

1. `Ctrl` and `1` to `9` sends the macro at once.
2. `Ctrl`, `Shift` and `1` to `0` inserts it into the input area.

The tenth macro is available the second way only, as `Ctrl` and `0` resets the font size.

## Local echo {#echo}

Paxon displays sent text itself. If the remote station echoes, switch off **Connection › Local echo** for this channel.

## Timestamp {#timestamp}

**Timestamp** under **Tools › Settings › General** puts the time of reception in front of the text. The tooltip at the left margin of a
line shows it in any case.

## Character set {#charset}

On reception Paxon detects the encoding itself. For sending, **Connection › Character set** applies, per connection:

| Choice | Use |
|---|---|
| **Latin-1** | preset; older mailboxes and terminals (Windows-1252) |
| **UTF-8** | current software |
| **Automatic** | UTF-8 as soon as the remote station uses it |

## Font size {#zoom}

`Ctrl` and `+` or `-` changes the font size in console, input area and monitor, `Ctrl` and `0` resets it. Font and colours are under
[Appearance and sounds](page:look-sound).
