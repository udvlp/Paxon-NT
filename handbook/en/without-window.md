By default Paxon ends with the last window. For remote or unattended operation the core can run independently of it.

## Setting the mode of operation {#modes}

1. Click the computer name at the right of the menu bar and choose **Reachable from other computers**.
2. On the page **Running without a window**, choose one of the four modes.
3. Click **OK** or **Apply**.

![The page »Running without a window« with the four modes](scene:without-window)

**only while a window is open**
:   Default. On exit Paxon saves open connections and resumes them at the next start, provided the remote station still holds the link. If
    [PaxNet](page:paxnet-overview) is switched on, the core goes on running until you log off.

**on after closing, until you log off**
:   The core stays active in the background after the last window. A new window takes over the existing connections.

**from your login, also without a window (service for you)**
:   The core starts with your login and uses the settings, rights and sound card of your user account.

**from the computer's start, also without a login (service of the computer)**
:   The core starts with the system. This mode suits a radio computer nobody logs in to.

»Now« below shows the current mode, the running time and the number of windows. When the mode is changed, Paxon removes the previous
service; its data is kept.

## Service for you {#user-service}

| System | Implementation |
|---|---|
| Linux | systemd unit `paxon-core.service` of the user |
| macOS | LaunchAgent `app.paxon.core`, in the system settings under the login items |
| Windows | task at login |

systemd ends the services of a user with the user's last session. If the core is to run beyond that, run `loginctl enable-linger`.

## Service of the computer {#system-service}

Setting it up requires administrator rights. The service runs under an account of its own and takes settings, stations and texts over into
its data folder:

| System | Data folder | Access for windows of this computer |
|---|---|---|
| Linux | `/var/lib/paxon` | members of the group `paxon` |
| macOS | `/Library/Application Support/Paxon NT` | members of the group `_paxon` |
| Windows | `%ProgramData%\Paxon NT` | the user who set up the service |

On Linux and macOS Paxon adds your account to the group; this takes effect after logging in again. With the service, the folder for
received files (`received`) and the folder of the remote commands are in the data folder too.

If the service still has data from an earlier setup, Paxon asks whether the present data should take its place. What is replaced stays in
the subfolder `before <date>` of the data folder, the keys of other computers too; the service then no longer knows them.

A window with the default settings file then works with the running service instead of starting a core of its own. On Windows the service is
called `PaxonCore`, runs under `LocalService` and gets the firewall rule »Paxon NT Core« for private and domain networks.

::: warning
On macOS a service of the computer has no access to the microphone. With the [soundmodem](page:soundmodem),
**from your login, also without a window** is required there. On Linux the service accesses the sound card directly through ALSA; if a
desktop session occupies it, choose the service for your account as well.
:::

It can be set up with the default settings file only, not in a window started with `--config`, and not from an AppImage.

## Question on exit {#exit}

If the core ends with the window and a connection is still up, Paxon asks when the window is closed:

- **Run in the background** keeps the connections without a window.
- **Exit** saves them for the next start.

**Do not ask again** makes the answer permanent. For running in the background this equals the second mode.

## Stopping the core {#stop}

**Stop Paxon completely** on the same page ends the core and all windows; those on other computers lose their connection as well. A service
that has been set up starts again with the next login or the next start of the computer.

## Troubleshooting {#trouble}

»Your user account may not work with it«
:   The account does not belong to the group of the service, or you have not logged in again since it was added.

The service does not start
:   The cause is in `paxon-core.log` in the data folder, on Linux also in `journalctl -u paxon-core`, on macOS in the system log, on Windows
    in the Event Viewer under the source `PaxonCore`. Refused connections are there as well.

The serial port is not accessible to the service
:   On Linux the account `paxon` must belong to the group of the device, usually `dialout`: `sudo usermod -aG dialout paxon`, then
    `sudo systemctl restart paxon-core`.
