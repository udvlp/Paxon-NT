A mailbox keeps messages, sorted by *boards*. You have it show a list, read what concerns you, and erase what is done.
Paxon recognizes such lists and saves you typing the numbers.

## Getting a list {#list}

Connect to the mailbox and ask for a list. The command depends on its software:

| Mailbox | List | Read |
|---|---|---|
| DieBox, OpenBCM, BayBox | `list paxon` | `read paxon 12` |
| FBB, BPQMail | `l` | `r 1234` |

In nearly every one `help` explains what it knows.

## Ticking messages {#mark}

In front of every line that Paxon recognizes as a message there is a small dot in the margin. A click turns it into a check
mark: *read*. Another click takes it away.

![A list in the mailbox: two messages marked to be read, one to be erased](scene:mailbox-list)

With the keyboard it is faster:

1. Press `F11`. The cursor jumps to the last line of the latest list.
2. Go through the list with the arrow keys. `R` or the space bar marks a message to be read, `E` to be erased. The same key
   once more takes the mark away.
3. Press `Enter`. Paxon sends the mailbox the commands for everything marked.
4. `F11` takes you back to the end.

`Ctrl` and `Up` jumps to the list before, `Ctrl` and `Down` forward again. The menu of the right mouse button has the same:
**Mark message to be read**, **Mark message to be erased** and **Send commands**.

A mailbox lets you erase only what is yours: messages from you or to you.

## Keeping a message {#save}

1. Choose **File › Save** and a name for the file.
2. Have the message shown.
3. Click **Save** once more, and the file is finished.

If the message contains a file, with 7Plus perhaps, Paxon recognizes it by itself. More about that is under
[Receiving files](page:receive-files) and [7Plus](page:seven-plus).

## Writing a message {#write}

The command for it is mostly `s` with the addressee, then the mailbox asks for the title. You may well write the text
beforehand: either with `Ctrl` and `Enter` in the input area, or in the [send dialog](page:send-files#text), which can also
add the character for the end.

## Login with a password {#login}

If the mailbox asks for a password, Paxon can work out the answer itself: [Passwords](page:passwords).

::: tip
The dot in the margin is missing? Then Paxon does not know the format of the list. Report it with the
link at the end of this page, with a few lines of the list and the name of the mailbox software, and Paxon will learn it.
:::
