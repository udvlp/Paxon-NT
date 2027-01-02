The Paxon window also runs as a web page in a desktop browser: [desktop.paxon.app](https://desktop.paxon.app/). Nothing is installed. Operation and
dialogs are those of the installed window; devices and connections are operated by the core on the *radio computer*. For phones and tablets
there is the app [Paxon Remote](https://remote.paxon.app/) instead.

## Requirements {#needs}

- A current desktop browser with JavaScript and WebAssembly.
- Paxon NT 4.0.4037 or later on the radio computer. The core there goes on running [without a window](page:without-window).
- A way over `wss://`, normally the [relay](page:relay). A page loaded over HTTPS may not open unencrypted WebSockets (`ws://`) to other
  computers; an address in the [local network](page:lan) therefore does not work.

## Setting up the access {#setup}

On the radio computer:

1. [Switch the relay on](page:relay#radio-computer).
2. Under **Reachable from other computers**, click **Allow a computer**, enter a name, for example `browser-laptop`, and click **Allow**.
3. Transfer the access line `paxon://connect?…` to the computer with the browser.

In the browser:

4. Open [desktop.paxon.app](https://desktop.paxon.app/). The dialog **Add another computer** appears.
5. Paste the line under **Access line** with `Ctrl+V`. The page does not take it from the clipboard by itself.
6. Click **OK**. Paxon tests the connection and switches to the radio computer.

From then on the page connects by itself to the computer chosen last. Further computers are added [at the right of the menu
bar](page:working-remotely#switch), as in the installed window.

The access line can also be appended to the address after a `#`: `https://desktop.paxon.app/#paxon://connect?…`. The browser does not send this
part to the web server, and the page removes it from the address bar at once.

::: warning
The access line contains the key and grants [full access](page:remote-overview#security). Never pass the address on with the line appended, and
do not bookmark it. Every browser gets an access of its own, so that it can be blocked individually.
:::

## Stored data {#storage}

The settings of the window, the input areas, the list of computers and their keys are in the browser's local storage. If the site data is
cleared, they are lost; the data of the radio computer is not affected.

On somebody else's computer:

1. Open the page in a private window and close it after use.
2. Then block the access on the radio computer under **Allowed computers**; see [Access](page:manage-access#allowed).

## Closing and interruption {#interrupted}

The core keeps the radio connections. They stay up when you close or reload the page or the network fails, provided the core
[goes on without a window](page:without-window). After an interruption the page reconnects by itself; the consoles then show the text received
in the meantime. Lines entered during the interruption are [not sent](page:working-remotely#interrupted).

Paxon is active in one tab per browser only. A second tab offers to take the window over with »Use it here«; the first one then gives it up.

## Differences from the installed window {#differences}

| Function | In the browser |
|---|---|
| Dialogs | frames within the page |
| [Sending files](page:send-files) | file chooser of the browser, or dragging onto the window |
| Received files | stay in the folder for received files on the radio computer; fetch them with [»Files on …«](page:working-remotely#fetch) |
| Files the window saves (text of a console, [recording](page:monitor#record), fetched files) | downloads of the browser |
| **Paste** in the context menu | the browser asks for permission; `Ctrl+V` needs none |
| Sounds | only after the first click in the page; a sound file of your own over 1 MB stays only until you close the page |
| Notifications | after permission; the browser asks when you switch them on or at the first notification |
| Keys of the browser | `Ctrl+W`, `Ctrl+N` and `Ctrl+T` do not reach Paxon |
| Update | not needed; the page is always the newest version and loads the matching one for a core with an older protocol |

Not included are:

- a core of its own with devices, and setting up services,
- [backup](page:backup) and the check for new versions,
- signing with [PGP](page:pgp); the radio computer still verifies received signatures,
- [updating the other side](page:manage-access#update).

## Troubleshooting {#trouble}

»The other computer cannot be reached«
:   The radio computer is switched off or not logged in at the relay, or the access contains an address only. Switch the relay on, then allow the
    browser again under the same name and use the new access line.

»The access line does not hold a relay …«; **OK** stays grey
:   The relay was not switched on at the radio computer when the browser was allowed. Switch it on, then allow the browser again under the
    same name and use the new access line.

»The other computer does not know this key«
:   The access has been blocked, or granted again under the same name. Allow the browser again.

»Paxon on the other computer is too old …«
:   The radio computer runs a version before 4.0.4037. Update it there.

»Paxon is already open in another tab.«
:   »Use it here« brings the window into this tab.

»Paxon has stopped because of an error.«
:   »Reload« starts the window again. The radio connections stay up.

The page asks for an access every time it is opened
:   The browser clears the site data when it closes, or the window is a private one.

No sounds or notifications
:   Click once in the page. Check in the settings of the browser whether the page may show notifications and play sound.
