If you use Paxon on one computer only, you do not need this part.

Paxon consists of two programs: the *core* (`paxon-core`) operates devices and connections, the *window* (`paxon`) displays them and takes
input. On a single computer the window starts the core by itself. In remote operation the core runs on the *radio computer*, the window on
another computer, in this part the *laptop*.

![The core on the radio computer, the window on the laptop](drawing:remote)

## Distribution {#where}

| Function | Place |
|---|---|
| Devices, sound card and PTT of the soundmodem | radio computer |
| Callsigns, channels, texts, beacons, remote commands | radio computer |
| Connections, text of the consoles, monitor | radio computer |
| Station database, passwords, verification of PGP signatures | radio computer |
| Folder for received files and incomplete files | radio computer |
| KISS and AGWPE server | radio computer |
| Look, language of the user interface, window positions | laptop |
| Sounds and notifications | laptop |
| Input areas, separate for each radio computer | laptop |
| Private PGP keys, signing | laptop |
| Recording of the monitor for Wireshark | laptop |

The dialogs are the same as in local operation. **Tools › Settings** therefore changes the settings of the radio computer, except for look,
sounds and notifications.

## Ways to the radio computer {#ways}

| Situation | Page |
|---|---|
| Both computers in the same network or directly reachable over VPN or HAMNET | [In the local network](page:lan) |
| Radio computer behind NAT, no port forwarding | [Over the relay](page:relay) |
| Computer without Paxon installed, with a browser only | [The window in the browser](page:browser) |
| Radio computer without a graphical desktop | [Server and Raspberry Pi](page:server) |
| Relay under your own administration | [Own relay](page:own-relay) |

LAN and relay are not mutually exclusive: an access with address and relay uses the address if it can be reached, otherwise the relay.

## Requirements {#needs}

- Paxon NT on both computers, preferably in the same version. For differences see [Versions](page:manage-access#versions).
- The core runs on the radio computer, even if nobody is logged in there or no window is open. The mode of operation is set as described in
  [Running without a window](page:without-window).
- A key of its own for every computer that connects.

Linux, macOS and Windows can be combined in any way.

## Security {#security}

By default the core can be reached from its own computer only. It is opened in the dialog **Reachable from other computers**.

- Every connection is end-to-end encrypted with the computer's key, in the LAN and over the relay alike.
- After five failed attempts the core rejects the address concerned for one minute.
- A blocked key becomes invalid at once.

::: warning
A key grants full access: transmitting under your callsign, all settings, and reading every file the core has access to, except key files.
There is no restricted access.
:::
