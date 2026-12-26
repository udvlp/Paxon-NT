Paxon recognises the start of a transfer by the protocol header and saves the file in the receive folder.

## Progress {#progress}

The status bar shows progress bar, file name and size:

![A file is coming in: 42 percent](scene:transfer#marks)

The bar (1) belongs to the selected channel; transfers on other channels run independently. At the end Paxon plays a sound and names the
location in the console. **Stop** on the toolbar ends the reception.

## Receive folder {#folder}

The folder is under **Tools › Settings › Files** at **Receive**; preset is the Downloads folder. Existing files are not overwritten; one
with the same name becomes `Antenna (1).jpg`, for example.

## Automatic reception {#automatic}

Didadit, YAPP, AutoBin, 7Plus and GoText are recognised. The same page sets when reception starts:

| Setting | Meaning |
|---|---|
| **always** | with every station |
| **not from BBS/node** | with terminals only, not with mailboxes and digipeaters |
| **never** | reception does not start |

What counts is the type of station, detected by Paxon or set by you in the [station database](page:stations#general).

## Resuming after an interruption {#resume}

Incomplete files of Didadit and YAPP are kept for 30 days. If the same file is sent again, the transfer continues where it broke off;
with YAPP the other side has to support that. AutoBin always starts from the beginning.

## Split files {#parts}

Paxon joins split files as soon as all parts are there. The same goes for 7Plus, including its
[error correction](page:seven-plus#damaged).

## Troubleshooting {#trouble}

Binary data in the console
:   Reception was not started. Check **Automatic reception** and the type of the station, and have the file sent again.

The transfer stalls
:   Check the path in the [monitor](page:monitor) or in the [link inspector](page:ax25#inspector). Frequent `REJ` and repeated I frames
    point to transmission errors or collisions.

::: warning
The checksums protect the transfer, not the content. Only open programs and documents from a trustworthy source.
:::
