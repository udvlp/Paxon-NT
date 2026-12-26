To receive you need not do anything: when the other station begins a transfer, Paxon recognizes the protocol and puts the
file into your folder for downloads.

## The progress {#progress}

At the left of the status bar a yellow bar runs, beside it are name and size of the file:

![A file is coming in: 42 percent](scene:transfer#marks)

The bar (1) shows the selected channel. On other channels transfers go on while you read elsewhere. When the file is there,
Paxon plays a sound and names its place in the console. **Stop** on the toolbar ends the reception.

## Where do the files go? {#folder}

Under **Tools › Settings › Files**, **Receive** names the folder. If there is a file of that name already, the new one is
called `Antenna (1).jpg`, for example; nothing is ever overwritten.

## What starts by itself {#automatic}

Paxon recognizes Didadit, YAPP, AutoBin, 7Plus and GoText by their first line. On the same page you decide whether the
reception begins then:

| Setting | Meaning |
|---|---|
| **always** | with every station |
| **not from BBS/node** | with terminals only; from mailboxes and digipeaters it stays text |
| **never** | Paxon only shows what comes |

Paxon recognizes by itself what kind of station it is; you can fix it in the [station database](page:stations).

## Going on after an interruption {#resume}

If a transfer with Didadit or YAPP breaks off, Paxon keeps the beginning for 30 days. Have the same file sent again, and it
goes on from there. With YAPP the other side has to be able to do that too. AutoBin always starts from the beginning.

## Files in parts {#parts}

If a file comes in parts, Paxon puts them together as soon as the last one is there. If one is missing, the others stay and
wait. The same goes for 7Plus, with a bit more to it: [7Plus](page:seven-plus).

## It does not work? {#trouble}

Instead of a file there are strange characters in the console
:   The reception has not started. See whether it is switched on under **Automatic reception**, and have the file sent again.

The other side sends, but nothing moves here
:   Look at the monitor. If blue lines come there, it just takes time; if many of them have `REJ`, the radio path is poor.

::: warning
Only open programs and documents if you trust the sender. Paxon checks whether a file has arrived intact, not whether it is
harmless.
:::
