7Plus encodes binary files as text, so that they can be stored and forwarded as messages in mailboxes. Paxon contains encoder, decoder
and error correction; no external program is needed.

## Receiving {#receive}

Read the messages with the parts in any order, best with the [marks in the list](page:mailbox#mark). Parts have the endings `.p01`,
`.p02` and so on, a file in one piece `.7pl`.

Paxon saves the parts in the receive folder and reports which are missing. With the last one it decodes the file, reports »7Plus file
decoded« and deletes the parts.

Both can be switched off under **Tools › Settings › Files**: **Join the parts automatically** and **Delete the parts afterwards**
(`decode_7plus` and `delete_7plus_parts` under `[files]` in `paxon.toml`).

## Error correction {#damaged}

Every line has a checksum. Paxon corrects single wrong characters itself. If lines are missing or cannot be corrected, it writes an
*error report* (`.err`):

1. Send the error report as a message to the sender of the file.
2. They create a *correction file* (`.cor`) with the missing lines from it.
3. Read the correction file. Paxon fills in the lines and decodes the file.

Until then the parts have to stay in the receive folder. Error report and correction file are those of 7PLUS 2.25.

## Sending {#send}

1. On the channel of the mailbox, choose **File › Send** and the protocol **7Plus**.
2. Choose the file, 8 MB at most.
3. In the following step, enter the send command under **Text before**, `s pictures@dl %n (%p/%q)` for example, and the end of message
   `^Z` under **Text after**. Every part then becomes a message of its own. Both are among the **Templates** too.
4. Click **Finish**.

The syntax of the send command depends on the mailbox software.

## Creating a correction file {#correction}

If you receive an error report on a file you have sent, Paxon creates the correction file and offers to send it. The original file has
to be in the same place, unchanged.

::: tip
On a direct connection between two terminals, Didadit is preferable: it transfers binary data, so with less overhead, and can resume
transfers.
:::
