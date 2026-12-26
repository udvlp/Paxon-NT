If you use Paxon on one computer only, you do not need this page.

This is about two computers in the same network: the radio is connected to the *radio computer*. You sit at the *laptop*.
Afterwards the window on the laptop shows the connections, consoles and stations of the radio computer, and what you type
goes on the air there. Paxon has to be installed on both, best in the same version.

## On the radio computer {#radio-computer}

1. At the right end of the menu bar, click the name of the computer and choose **Reachable from other computers**.
2. On the page **Access**, choose **In the local network** and click **Apply**.
3. Below it you now see at which address Paxon can be reached, in the picture `192.0.2.34`. Write it down.

![The dialog »Reachable from other computers« with a laptop allowed](scene:remote-access)

Reachable does not mean allowed yet. Each computer needs an access of its own:

4. Click **Allow a computer**.
5. Give the laptop a name, for example `laptop`, and click **Allow**.
6. Paxon shows the *access line* of the laptop, as text and as a QR code. Click **Copy** and take the line to the laptop,
   on a USB stick for example.

![The access line for the laptop as a QR code and as text](scene:allow-computer)

::: warning
The access line holds the key to your Paxon. Whoever has it and reaches your network can transmit under your callsign.
Give it to this one computer only and delete the file afterwards.
:::

## On the laptop {#laptop}

1. At the right end of the menu bar, click the name of the computer and choose **Add another computer**.
2. Paste the line under **Access line**. If you have just copied it, it is already taken in. Paxon takes it apart at once;
   the field is empty again afterwards.
3. Click **By hand** and enter the address of the radio computer under **Address**: `192.0.2.34`. Without a relay it is
   not in the access line.
4. Under **Short name** you can give the radio computer a name for the menu bar, for example `funkpc`.
5. Click **OK**.

![The dialog »Add another computer« with the address of the radio computer](scene:add-computer)

Paxon tries the connection and switches to the radio computer. At the right end of the menu bar it now says `funkpc` with
a globe instead of the screen, and the consoles show what went on there last. At the next start the laptop connects again
by itself.

## Switching back and forth {#switch}

A click on the name at the right end of the menu bar opens the list of the computers. The first entry is always the one
you sit at. All connections stay when you switch.

Paxon has to run on the radio computer while you work from the laptop. If it is to go on without an open window, set that
in the same dialog on the page **Running without a window**.

## Locking a computer out again {#block}

On the radio computer, open **Reachable from other computers**, select the computer under **Allowed computers** and
click **Block**. It is disconnected at once and does not get in again with its access line. If a laptop is lost, do this
first.

## If it does not work {#trouble}

»The other computer cannot be reached«
:   Is Paxon running on the radio computer, and is the address right? Otherwise it is mostly its firewall: it has to let
    TCP port 7040 through from the local network. On Windows, allow Paxon access in private networks; on Linux with
    ufw, `sudo ufw allow 7040/tcp` helps.

»The other computer does not know this key«
:   The laptop is blocked there, or has been allowed anew under the same name since. Allow it once more and take the new
    line.

It worked yesterday
:   The router has given the radio computer another address. Set the router so that it always gets the same one.

**OK** stays grey
:   Something is still missing; the text above it says what.
