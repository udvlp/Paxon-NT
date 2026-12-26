At the top the console for reading, below it the input area for writing. This page tells what the two can do that you do
not see at first glance.

## Writing {#input}

`Enter` sends the line the cursor is in. Lines you have sent stay in the input area; go there and press `Enter` again, and
they go out once more. That is how you repeat a long command.

- `Ctrl` and `Enter` starts a new line without sending. With it you prepare a text.
- `Ctrl`, `Shift` and `Enter` sends the line without a line end. You rarely need that, for entering a single character
  perhaps.
- `^` and a letter sends a control character: `^Z` is the character `Ctrl` and `Z` that ends a message in many
  mailboxes.

If you paste several lines from the clipboard, Paxon sends nothing until you press `Enter`.

## Reading back {#scroll}

The mouse wheel, the scroll bar and `Page Up` go back in the console. If new text comes meanwhile, the view stays where
you are reading. `F11` takes you to the end and back to the input area.

`Tab` goes from the console to the input area, `Shift` and `Tab` back.

![Console, input area and monitor](scene:main-connected)

## Finding and copying {#find}

**Edit › Find** or `Ctrl` and `F` searches the area you are in. `Ctrl` and `G` jumps to the next match.

You select text with the mouse button held down, `Ctrl` and `C` copies it. **Edit › Clear output window** empties the
console of the channel; Paxon asks first.

## Writing along into a file {#save}

**File › Save** writes everything that appears in the console of this channel from now on into a file. The status bar shows its
name. A second click on **Save** ends it. If the file is there already, you can replace it or append to it.

If the text is there already, select it first: **Save** then writes only that passage into the file.

## Text macros {#macros}

Ten short texts are on keys, the details of your station perhaps, or a greeting.

1. Under **Tools › Settings › Texts**, choose »Text macro 1 (Ctrl+1)« at the top and write your text.
2. On a connected channel press `Ctrl` and `1`: the text goes out at once.
3. With `Ctrl`, `Shift` and `1` it only goes into the input area, and you can still change it.

The tenth macro is there the second way only, with `Ctrl`, `Shift` and `0`: `Ctrl` and `0` resets the size of the font.

## Local echo {#echo}

Normally the console also shows what you write yourself, in red. Some stations send everything back, and you see it twice.
For those, switch off **Connection › Local echo**; it goes for this channel only.

## Time of the lines {#timestamp}

With **Timestamp** under **Tools › Settings › General** the time it came is in front of the text. Paxon knows it without
the check mark too: hold the mouse on the margin to the left of a line.

## Accented letters {#charset}

When reading, Paxon recognizes by itself how accented letters are written. When sending, it takes the older way that
nearly all mailboxes understand. If the other station sees garbage from you, choose **Connection › Character set**:

| Choice | What for |
|---|---|
| **Latin-1** | the setting at first; older mailboxes and terminals |
| **UTF-8** | new programs and Linux |
| **Automatic** | UTF-8 as soon as the other station uses it itself |

## Larger and smaller {#zoom}

`Ctrl` and `+` enlarges the text in console, input area and monitor, `Ctrl` and `-` makes it smaller, `Ctrl` and `0` resets
it. Font and colours are under [Look and sounds](page:look-sound).
