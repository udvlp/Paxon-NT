7Plus turns a file into text, so that it can be kept as an ordinary message in a mailbox. Large files become several parts.
It used to take a program of its own, Paxon does it itself.

## Receiving {#receive}

Read the messages with the parts in the mailbox, fastest with the [check marks in the list](page:mailbox#mark). The order
does not matter. You recognize parts by endings like `.p01`, `.p02`, and a file in one piece by `.7pl`.

Paxon saves every part in your folder for received files and reports which are still missing. When the last one is there, it
puts the file together and writes »7Plus file decoded« into the console. Then it deletes the parts.

You can switch off both under **Tools › Settings › Files**: **Join the parts automatically** and
**Delete the parts afterwards**.

## If something is damaged {#damaged}

Every line has a checksum. A single wrong character is repaired by Paxon itself. If lines are lost, it writes an *error
report*, a small file ending in `.err`:

1. Send the error report as a message to the one the file came from.
2. They send a *correction file* ending in `.cor` that contains only the missing lines.
3. Read it like the parts. Paxon fills in the lines and puts the file together.

Do not delete the parts until then.

## Sending {#send}

1. Connect to the mailbox and choose **File › Send**.
2. Choose the protocol **7Plus** and the file on the next page. It may have 8 MB at most.
3. In the step after that, enter the command for a message under **Text before**, `s pictures@dl %n (%p/%q)`
   perhaps, and `^Z` under **Text after**. Then every part becomes a message by itself. Both are among the **Templates**
   too.
4. Click **Finish**.

The exact command for new messages is shown by `help` in the mailbox.

## Somebody needs lines again {#correction}

If you get an error report about a file you have sent, Paxon makes the correction file by itself and asks whether to send it
at once. For that the file must still be where you sent it from, unchanged.

::: tip
Between two Paxon stations that are connected directly you do not need 7Plus. Didadit is faster and goes on after an
interruption.
:::
