Paxon recognises the message lists of the common mailbox systems. Messages in them can be marked for reading or erasing; Paxon sends
the commands for it.

## Requesting a list {#list}

The commands for listing and reading depend on the mailbox software:

| Mailbox | List | Read |
|---|---|---|
| DieBox, OpenBCM, BayBox | `list paxon` | `read paxon 12` |
| FBB, BPQMail | `l` | `r 1234` |

## Marking messages {#mark}

List lines that were recognised have a dot in the margin. A click marks the message for reading, another one removes the mark.

![A list in the mailbox: two messages marked to be read, one to be erased](scene:mailbox-list)

With the keyboard:

1. `F11` puts the cursor on the last line of the latest list.
2. `R` or the space bar marks for reading, `E` for erasing; the same key removes the mark.
3. `Enter` sends the commands for all marked messages.
4. `F11` returns to the end.

`Ctrl` and `Up` or `Down` goes to the previous or next list. The context menu has the same functions: **Mark message to be read**,
**Mark message to be erased** and **Send commands**.

Whether a message may be erased is decided by the mailbox, usually for your own messages only.

## Saving messages {#save}

1. Start the log with **File › Save**.
2. Retrieve the message.
3. End the log with **Save**.

Files contained in messages, 7Plus parts for example, are recognised by Paxon, see [Receiving files](page:receive-files) and
[7Plus](page:seven-plus).

## Writing messages {#write}

The usual command is `s` with addressee or board, after which the mailbox asks for the title. Text can be prepared in the input area
with `Ctrl` and `Enter`, or sent through the [send dialog](page:send-files#text) including command and end of message.

## Login with a password {#login}

Paxon answers the password requests by BayCom, MD5 and DieBox, see [Passwords](page:passwords).

::: tip
If there are no dots in the margin, Paxon does not know the format of the list. A report through the link at the end of this page, with
some lines of the list and the name of the mailbox software, is enough to add it.
:::
