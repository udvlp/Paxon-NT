Keys, [folders and files](page:reference#files) and [command line options](page:reference#command-line). On macOS, `Cmd` corresponds to
`Ctrl`.

## Channels {#channels}

| Key | Effect |
|---|---|
| `F1` to `F10` | channel 1 to 10 |
| `Shift` and `F1` to `F10` | channel 11 to 20 |
| `Ctrl` and `F1` to `F10` | channel 21 to 30 |
| `F12` | monitor and stations heard |
| `Esc` | command line: `c DB0XYZ` connects, `d` disconnects |

## Input area {#input}

| Key | Effect |
|---|---|
| `Enter` | sends the line the cursor is in |
| `Ctrl` and `Enter` | new line without sending |
| `Ctrl`, `Shift` and `Enter` | sends the line without the final CR |
| `Ctrl` and `1` to `9` | sends the text macro 1 to 9 |
| `Ctrl`, `Shift` and `1` to `0` | inserts the text macro 1 to 10 into the input area |

## Console {#output}

| Key | Effect |
|---|---|
| `Tab` | from the console to the input area |
| `Shift` and `Tab` | from the input area to the console |
| `Page Up`, `Page Down` | one page back or forward |
| `Ctrl` and `Page Up`, `Page Down` | one line back or forward |
| `Ctrl` and `Home`, `End` | to the beginning or to the end |
| `Ctrl` and `F` | find |
| `Ctrl` and `G` | find next |
| `Ctrl` and `+`, `-` | larger or smaller font |
| `Ctrl` and `0` | font size as set |
| `Ctrl` and `E` | local echo on or off |
| `Ctrl` and `H` | shows details of the connection |

## Mailbox lists {#mailbox}

| Key | Effect |
|---|---|
| `F11` | to the last list, again: to the end |
| `R` or space bar | marks a message to be read |
| `E` | marks a message to be erased |
| `Enter` | sends the commands for the marks |
| `Ctrl` and `Up`, `Down` | list before or after |

## Editing text {#edit}

| Key | Effect |
|---|---|
| `Ctrl` and `C` | copy |
| `Ctrl` and `X` | cut |
| `Ctrl` and `V` | paste |
| `Ctrl` and `A` | select all |

## In the dialogs {#dialogs}

| Key | Where | Effect |
|---|---|---|
| `F1` to `F12` | **Connect** | selects the radio channel |
| `Ctrl` and `Up`, `Down` | list of devices | moves the device |
| `Ins`, `Del` | list of stations | adds a station or removes it |
| `Enter` | stations heard | opens **Connect** with the station |

::: since 4.0.4058
`F1` opens the page of the manual about the dialog, or about the page it shows, in the browser; **Info › Manual** opens the contents. In
**Connect** and **Send**, `F1` selects a channel as in the main window.
:::

Underlined letters are access keys: `Alt` and `F` opens the menu **File**. They do not exist on macOS.

::: since 4.0.4064
The columns of a list can be dragged to another place by their headers; the divider between two headers changes the width. Paxon
remembers the order.
:::

## Experiments {#experiments}

**Tools › Settings › Advanced › Experiments** switches on features that are still on trial. They may change or be removed again. An
experiment applies to the core and so to all its windows.

The dialog tells what each experiment does. A greyed switch means that the connected core does not have the experiment; the text below it
says on which computer that core runs. When an experiment is switched off, **Apply** also removes what was set up with it.

## Folders and files {#files}

Settings and data are in one folder:

| System | Folder |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

| File or folder | Contents |
|---|---|
| `paxon.toml` | callsigns, devices, channels, texts, folders, experiments |
| `client.toml` | look, sounds, notifications, splash screen, check for new versions |
| `state.toml`, `client.state.toml` | stored connections, window positions, entries used last |
| `paxon.toml.bak` | settings before a conversion or an import |
| `paxon.toml.broken` | settings that could not be read; Paxon then begins with the defaults |
| `paxon-cores.toml` | other computers this Paxon works on, with their keys |
| `paxon-clients.toml`, `paxon-relay.key` | keys of the computers allowed, key for the relay |
| `paxon-mailbox` | messages and users of the [mailbox of PaxNet](page:paxnet-mailbox) |
| `paxon-paxnet.state` | connections of PaxNet between the end and the next start |
| `paxon-ax25.toml` | stations that do not know `SABME`; for 30 days Paxon connects to them with `SABM` at once |
| `paxon-convers.toml` | what visitors have set in the [convers](page:convers): `/personal`, width, character set |
| `paxon-axudp-10093.state` | stations of the [AXUDP user access](page:axudp-users) with their addresses; instead of 10093 its UDP port |
| `Database` | station database |
| `Station Keys` | public PGP keys of the stations |
| `Sound` | sounds |
| `Text Buffers` | text of the consoles and contents of the input areas |
| `Incomplete Files` | incomplete files for resuming |
| `Backups` | state before a [backup](page:backup) was restored |
| `paxon.log`, `paxon-core.log` | logs, with the ending `.old` the previous one |

Received files are in the [receive folder](page:receive-files#folder). Quit Paxon before changing files by hand.

::: warning
The folder contains passwords and keys in plain text. For error reports, pass on the
[diagnosis package](page:backup#diagnosis) only.
:::

## Command line {#command-line}

Options of `paxon`:

| Option | Effect |
|---|---|
| `--config test.toml` | uses this settings file, for a second callsign for example |
| `--lang EN` | starts in this language: `DE`, `EN`, `FR`, `ES`, `IT`, `PT` or `NL` |
| `--import-registry` | imports the settings of [Paxon 3](page:from-paxon3) again |
| `--import-reg old.reg` | imports them from an export of the Registry Editor |
| `--version` | prints the version |

Every settings file has companion files of its own, `test.toml` for example `test.client.toml`, `test.state.toml` and
`test.client.state.toml`. With different settings files in separate folders, Paxon can run several times. On macOS
the program is in `Paxon.app/Contents/MacOS`.

## Paxon without a window {#core}

`paxon-core` serves devices and connections and is normally started by the window. Calling it directly is meant for computers without a
graphical desktop:

| Option | Effect |
|---|---|
| `--config FILE` | uses this settings file |
| `--listen ADDRESS` | accepts connections of windows on other computers at this address, port 7040 by default |
| `--foreground` | also prints the log in the terminal |
| `--install-service`, `--uninstall-service` | installs or removes the core as a service |
| `--service-status` | shows the state of the service |
| `--system`, `--user` | selects the system-wide service or that of the user |
| `--take-data FILE` | hands the data of these settings to the system-wide service |
| `--replace-data` | replaces data the service has already; it stays in the subfolder `before <date>` |
| `--setup-paxnet` | sets up PaxNet in a dialogue |
| `--edit` | opens the settings in an editor and checks them before applying |
| `--check` | checks the settings without changing them |
| `--list-devices` | lists serial ports, modems and sound cards |
| `--status` | shows the state of the running core; machine-readable with `--json` |
| `--node CALLSIGN` | opens the prompt of PaxNet as its sysop |
| `--add-client NAME` | creates a key for another computer; with `--qr` as a QR code too |
| `--remove-client NAME`, `--clients` | revokes a key, lists all |
| `--relay URL` | sets the relay the core is reached through; `off` switches it off |
| `--backup FILE` | makes a backup; with `--with-texts` including the texts, with `--with-keys` the passwords and keys |
| `--restore FILE` | restores a backup; with `--with-keys` also the keys for other computers and the relay, only if this computer replaces the one backed up |
| `--diagnosis FILE` | writes a diagnosis package |
| `--install-update VERSION` | installs this version on Linux, or the newest with `latest` |
| `--version`, `--help` | prints version or help |

::: since 4.0.4069
`--without-mail` leaves out the messages of the mailbox of PaxNet with `--backup`, and leaves those there are as they are with `--restore`.
:::

::: since 4.0.4060
`--setup-core` asks for the access for other computers, in the own network or over a relay, and sets up the service, see
[Server and Raspberry Pi](page:server#service). It works on the same settings as `--setup-paxnet`.
:::

::: since 4.0.4061
`--self-update` installs the newest version through the running core, as a system-wide service without administrator rights, see
[Update](page:server#update). If no core runs, it replaces an AppImage or the macOS app itself, starts the installer on Windows and requires
`sudo` with the Linux packages. It does not update a ZIP or `tar.gz`.
:::

::: since 4.0.4066
`--check --ports` checks the devices of the running core without sending and names the remedy for each point, see
[Checking](page:devices#check). The exit codes are those of `--status`: 0 without an error, 1 with one, 2 without a running core.
:::

::: since 4.0.4071
`paxon-core --api` and `--mcp` connect scripts and AI agents to the running core, `--files FOLDER` opens up a folder for files to them,
`--access FILE` leads to the core on another computer with the access line in this file, see [Scripts and AI agents](page:scripts).
:::

`--status` and `--node` take the user's running core, else that of the system-wide service, and start none. `--setup-paxnet` and `--edit` work
on the settings of the system-wide service (macOS: the user's), all others without `--system` on the user's. `--listen` applies to this run in
place of `listen` in the settings file, together with `--install-service` permanently. `--install-service --system` restarts a service that
runs already.

The Linux packages contain a man page: `man paxon-core`.

Setting up a computer without a graphical desktop is described in [Server and Raspberry Pi](page:server) and
[PaxNet without a desktop](page:paxnet-headless).
