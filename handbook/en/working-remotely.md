Once a radio computer has been added, the window works with the core there. Operation and dialogs are those of local operation; there are
differences with files, several windows and an interrupted link.

## Switching computers {#switch}

The name at the right of the menu bar opens the list of computers. On the keyboard `Ctrl` with the key left of `1` opens it.

![The list of computers in the menu bar](scene:computers)

- The first entry is your own computer, marked »(local)«.
- A screen beside the name stands for your own computer, a globe for another one.
- The dot at the symbol is green while the link is up, otherwise red.
- The tooltip gives version, mode of operation, running time and number of windows, as well as address and login at the relay.

When you switch, the radio connections of both computers stay up, provided the core there
[goes on without a window](page:without-window). At the next start Paxon connects to the computer chosen last.
The window keeps the lists in the dialog **Connect** separately for each computer.

## Sending files {#send}

[Sending files](page:send-files) selects files on the laptop. Paxon first uploads them to the radio computer; the status bar shows the
progress. The transfer by radio starts afterwards. From then on an interrupted link to the laptop no longer affects it. If the other station
disconnects during the upload, Paxon does not send the file and reports it.

## Fetching files {#fetch}

Received files are on the radio computer. »Files on …« in the menu **File** shows its folders, starting with the folder for received files:

1. Select the file; **Parent folder** leads to the other folders and drives.
2. Click **Download** and choose where to save it on the laptop.

![The folder for received files on the radio computer](scene:computer-files)

Key files cannot be downloaded. The same view appears when you choose a folder in the settings, since that folder is on the radio computer.

## Several windows {#windows}

Several windows can work with one core at the same time, one at the radio computer and one on the laptop for example. All show the same
connections, consoles and settings; text sent appears everywhere. The input area belongs to the individual window.

If two windows change the settings at the same time, the first change counts. The other window reports which computer it came from and adopts
the new state; then repeat your own change.

On the same computer another program start opens a second window only if **Starting Paxon again opens another window with the same
connections** is switched on under **Running without a window**.

## Interrupted link {#interrupted}

If the link to the radio computer is lost, a notice appears above the consoles after three seconds:

![Notice of the interrupted link to the radio computer](scene:link-lost)

- Paxon reconnects by itself, eventually every ten seconds. **Try now** triggers an attempt at once.
- **Work on this computer** switches to the local core.
- The radio computer meanwhile continues radio connections and transfers in progress. After reconnecting, the consoles show the text received
  in the meantime.
- Lines entered during the interruption are not sent, not even later. The notice gives their number.

If the radio computer cannot be reached at program start, Paxon repeats the attempt as long as the question is open.
**Work on this computer** starts the local core instead.

## Restrictions {#limits}

- Services are set up at the radio computer itself, not from the laptop. For the accesses see
  [Allowed computers](page:manage-access#allowed).
- **File › Backup** covers your own computer only. Back up the radio computer there or with
  [`paxon-core --backup`](page:server#backup).
- Each window plays sounds and shows notifications according to its own settings.

## Troubleshooting {#trouble}

The link breaks repeatedly
:   Check the Wi-Fi and the power-saving functions of both computers. The radio computer must not go to sleep.

»… no longer knows this computer«
:   The key was blocked or replaced. Allow the computer there again and enter the new access line with **Enter new access**.

»Paxon on the other computer is too old …«
:   The function requires a newer version on the radio computer; see [Updating the other side](page:manage-access#update).
