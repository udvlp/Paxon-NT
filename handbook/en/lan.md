This page describes remote operation in the local network. Devices and connections run on the *radio computer*, operated from a second
computer, here the *laptop*. Paxon is installed on both, preferably in the same version.

## Setting up the radio computer {#radio-computer}

1. Click the computer name at the right of the menu bar and choose **Reachable from other computers**.
2. On the page **Access**, choose **In the local network** and click **Apply**.
3. Note the address shown below, `192.0.2.34` in the picture. Another address or a port other than 7040 can be set under **More**.

![The dialog »Reachable from other computers« with a laptop allowed](scene:remote-access)

Every computer that connects needs a key of its own:

4. Click **Allow a computer**.
5. Enter a name, `laptop` for example, and click **Allow**.
6. Transfer the *access line* shown to the laptop with **Copy**.

![The access line for the laptop as a QR code and as text](scene:allow-computer)

::: warning
The access line contains the key. Whoever has it and reaches the network can transmit under your callsign. Transfer it in a secure way
and delete copies afterwards.
:::

## Setting up the laptop {#laptop}

1. Click the computer name at the right of the menu bar and choose **Add another computer**.
2. Paste the line under **Access line**; Paxon takes it from the clipboard by itself. The field is cleared once evaluated.
3. Click **By hand** and enter the address of the radio computer under **Address**: `192.0.2.34`. Without a relay it is not part of the
   access line.
4. **Short name** sets the name in the menu bar, `funkpc` for example; left empty, the name of the other computer applies.
5. Click **OK**.

![The dialog »Add another computer« with the address of the radio computer](scene:add-computer)

Paxon tests the connection. If it fails, the dialog names the reason and adds the computer all the same if you want.

Paxon switches to the radio computer. The menu bar shows `funkpc` with a globe, the consoles show the history there. At the next start the
laptop connects again by itself.

## Switching between computers {#switch}

A click on the computer name opens the list; the first entry is your own computer. Existing radio connections stay up when you switch.

Paxon must be running on the radio computer; for operation without an open window see [Running without a window](page:without-window).
Files, several windows and interrupted links are covered in [Working on the other computer](page:working-remotely).

## Revoking access {#block}

On the radio computer, select the entry under **Allowed computers** and click **Block**. The connection is ended at once and the key
becomes invalid. If a computer is lost, do this without delay.

## Troubleshooting {#trouble}

»The other computer cannot be reached«
:   Check that Paxon is running on the radio computer and that the address is right. Its firewall has to admit TCP port 7040 from the
    local network, on Linux with ufw through `sudo ufw allow 7040/tcp`, on Windows by allowing access in private networks.

»The other computer does not know this key«
:   The access was blocked, or granted again under the same name. Allow the computer again and use the new access line.

The connection no longer works after some time
:   The radio computer has received another address by DHCP. Set up a fixed assignment in the router.

**OK** is grey
:   The text above it names what is missing.
