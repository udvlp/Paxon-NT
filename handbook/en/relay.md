A *relay* connects computers that cannot reach each other directly, behind NAT, CGNAT or in a mobile network for example. Radio computer and
laptop both establish an outgoing connection to the relay; port forwarding, dynamic DNS and VPN are not needed. Within one network the
[direct way](page:lan) is sufficient.

![Radio computer and laptop connect to the relay by outgoing connections](drawing:relay)

## Requirements {#needs}

- Paxon is running on the radio computer; see [Running without a window](page:without-window).
- Both networks permit outgoing HTTPS (TCP port 443).
- The core logs in at the relay only after it has been switched on explicitly.

## Setting up the radio computer {#radio-computer}

1. Click the computer name at the right of the menu bar and choose **Reachable from other computers**.
2. On the page **Access**, switch on **Also over the internet (relay)** and click **Apply**.
3. Wait until »Logged in at the relay« appears with the *relay ID*.
4. Click **Allow a computer**, enter a name and click **Allow**.
5. Transfer the access line to the laptop.

![The page »Access« with the relay switched on](scene:relay)

The public relay `wss://relay.paxon.app` is preset. Another address, such as that of your [own relay](page:own-relay), is entered after a
click on **More**.

::: tip
Switch the relay on before allowing a computer. The access line then contains relay and ID; an access granted earlier lacks them.
:::

## Setting up the laptop {#laptop}

1. Click the computer name at the right of the menu bar and choose **Add another computer**.
2. Paste the access line, or choose an image of the code with **QR picture**.
3. Enter a short name and click **OK**.

If the laptop is in the same network at times, enter the local address under **By hand** as well. Paxon tries the address first, then the
relay.

For an access granted before the relay was switched on, **Relay** and **Relay ID** can also be added under **By hand**; see
[Changing the access](page:manage-access#change).

Without an installation on the laptop, a browser is sufficient; see [The window in the browser](page:browser).

## Privacy {#privacy}

The connection is encrypted between window and core. The relay has no keys and can read neither callsigns nor texts nor files. It processes:

- the IP addresses of both computers,
- the relay ID,
- login and logout, start and duration of the sessions, and the amount of data,
- name and version of the programs on both sides, and whether they come from a release of Paxon.

Whoever knows the relay ID can find out whether the core is logged in, but cannot reach it without a key. Details on the public relay are in
its [privacy policy](https://paxon.app/en/privacy.html#relay).

## Limits of the public relay {#limits}

| Quantity | Limit |
|---|---|
| Simultaneous sessions per core | 8 |
| Data rate per session and direction | 256 kbit/s |
| Amount of data per core and day (UTC) | 200 MB |

This is sufficient for packet operation; for large file transfers between the computers the direct way is preferable.

## Troubleshooting {#trouble}

»Not logged in at the relay«
:   The message names the reason. Check internet access, DNS and the address of the relay; it starts with `wss://`. The core repeats the login
    by itself.

»The other computer cannot be reached«
:   The radio computer is not logged in at the relay or is switched off. Without a mode for the background, Paxon ends there with the last
    window.

»The relay ID is not valid«
:   The ID has 26 characters. Take it from the dialog **Reachable from other computers** of the radio computer.
