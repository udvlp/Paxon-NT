**File › Send** transfers files and texts on the selected channel, with one of the usual binary protocols or as plain text.

## Sequence {#steps}

1. Select the connected channel, then **File › Send**.
2. Choose **File(s)** on the left and the protocol on the right, then **Next**.
3. Put the files together with **Add**. Size and, where known, the estimated time are shown below them: from the last transfer on
   this connection, else from the data rate of the radio channel (soundmodem, AATiS modems).
4. Click **Finish**; further steps are optional.

![The send dialog with the choice of the protocol](scene:send)

Several files are sent one after the other. The [status bar](page:receive-files#progress) shows the progress, **Queue** in the same
dialog the files waiting. **Stop** on the toolbar ends the running transfer.

Files can also be dragged from the file manager onto the console, a channel of the bar or the send dialog.

## Protocols {#protocol}

Both sides must support the protocol:

| Protocol | Features | Found in |
|---|---|---|
| **Didadit** | checksum per block, resumes after an interruption | Paxon and other newer terminals |
| **YAPP** | checksums (YappC) and resuming if the other side supports them | BPQMail and many programs outside Germany |
| **AutoBin** | checksum at the end, does not resume | almost all German terminals, DieBox, OpenBCM |
| **7Plus** | text encoding with error correction for messages, see [7Plus](page:seven-plus) | mailboxes |
| **GoText** | text saved as a file at the receiving end | some terminals |
| **Text** | no protocol | any remote station |

## Shrinking pictures {#picture}

At 1200 bit/s the throughput is little more than 100 bytes/s at best; a photo of 3 MB would take over seven hours. **Shrink picture**
converts the selected picture before sending. **Longer edge** and **Quality** determine the result; preview and transfer time follow
along.

![A photo is shrunk before sending](scene:shrink-picture)

The original file is not changed. **Paste picture** takes a picture from the clipboard.

## ZIP and splitting {#zip}

**Send as ZIP if that makes it smaller** compresses every file where it pays. The remote station has to unpack it.

**Split** in the following step cuts up large files, into parts of 10 kB for example (format BinSplit). After an interruption only the
missing parts have to be repeated. Paxon joins such parts itself on reception.

## Sending texts {#text}

1. In the first step, choose **Text input** instead of **File(s)**.
2. Enter or paste the text.
3. For a message to a mailbox, enter the command under **Text before** in the next step, `s dl2abc Hello` for example, and the end of
   message `^Z` under **Text after**.
4. Click **Finish**.

Both texts can be stored as **Templates**. In them `%n` stands for the file name, `%p` for the number of the part and `%q` for the
number of parts.

Texts can be [signed with PGP](page:pgp#sign) in the last step.

## Troubleshooting {#trouble}

The transfer does not start
:   The other side does not know the protocol or has switched off automatic reception.

**Finish** is grey
:   The channel is not connected, or no file has been chosen.
