With **File › Send** you send files and longer texts. A dialog takes you through it in four steps at most, and mostly the
second one is enough: choose the file, **Finish**.

## Step by step {#steps}

1. Connect to the station and select its channel.
2. Choose **File › Send**. Tell the other station beforehand if somebody is sitting there.
3. Choose **File(s)** on the left and the protocol on the right. Click **Next**.
4. Click **Add** and pick the files. Below them you see how large they are and about how long it takes.
5. Click **Finish**.

![The send dialog with the choice of the protocol](scene:send)

The files go out one after the other. The [status bar](page:receive-files#progress) shows how far Paxon has come; meanwhile
you can work on other channels. What is still waiting is in the same dialog under **Queue**. **Stop** on the toolbar ends
the transfer that is running.

It is faster with the mouse: drag a file from the file manager onto the console or onto a channel of the bar. The dialog
opens, and the file is in it already.

## Which protocol? {#protocol}

Both sides have to know the same one. If you know nothing about the other one, ask, or try them in this order:

| Protocol | What for |
|---|---|
| **Didadit** | Paxon and other newer programs. Checks every section and goes on after an interruption. |
| **YAPP** | Mailboxes like BPQMail and many programs outside Germany. Resumes if the other side can. |
| **AutoBin** | nearly every German terminal program, DieBox and OpenBCM. Checks at the end, does not resume. |
| **7Plus** | files that are to be kept as a message in a mailbox, see [7Plus](page:seven-plus). |
| **GoText** | texts to other terminals that go straight into a file there. |
| **Text** | plain text, as if typed by hand. The other side needs to know nothing. |

## Shrinking pictures {#picture}

A photo from a phone has several megabytes. At 1200 bit/s it would take hours. So:

1. Select the picture in the list and click **Shrink picture**.
2. Set under **Longer edge** and **Quality** what is good enough for you. The picture and the time below it show you the
   result.
3. Click **OK**.

![A photo is shrunk before sending](scene:shrink-picture)

Your original stays as it is. **Paste picture** takes a picture from the clipboard, a screenshot perhaps.

## As ZIP and in parts {#zip}

**Send as ZIP if that makes it smaller** packs every file where it pays. The other station has to unpack it.

Large files can be cut up in the step after that with **Split**, into 10 kB per part perhaps. If the connection breaks, only
one part is missing. A Paxon station puts the parts together by itself.

## Writing a text {#text}

1. In the first step, choose **Text input** instead of **File(s)**.
2. On the next page write your text or paste it.
3. For a message in a mailbox go one more step with **Next**: tick **Text after** there and enter `^Z`, the character for the
   end of the message.
4. Click **Finish**.

With **Text before** you first send a line like `s dl2abc Hello`, then the command is included. You keep both texts with
**Templates**. In them `%n` becomes the name of the file, `%p` the number of the part and `%q` the number of all parts.

A text can be signed with PGP in the last step, see [PGP](page:pgp).

## It does not work? {#trouble}

Nothing happens for a long time
:   The other side does not know the protocol. Stop and try another one.

**Finish** is grey
:   The channel is not connected, or no file has been chosen yet.
