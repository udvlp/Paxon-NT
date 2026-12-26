All keys at a glance, then the [folders and files](page:reference#files) of Paxon and its
[options](page:reference#command-line) on the command line. On the Mac `Cmd` works like `Ctrl`.

## Channels {#channels}

| Key | Effect |
|---|---|
| `F1` to `F10` | channel 1 to 10 |
| `Shift` and `F1` to `F10` | channel 11 to 20 |
| `Ctrl` and `F1` to `F10` | channel 21 to 30 |
| `F12` | monitor and stations heard |
| `Esc` | command line: `c DB0XYZ` connects, `d` disconnects |

## Writing {#input}

| Key | Effect |
|---|---|
| `Enter` | sends the line the cursor is in |
| `Ctrl` and `Enter` | new line without sending |
| `Ctrl`, `Shift` and `Enter` | sends the line without a line end |
| `Ctrl` and `1` to `9` | sends the text macro 1 to 9 |
| `Ctrl`, `Shift` and `1` to `0` | puts the text macro 1 to 10 into the input area |

## Reading {#output}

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
| `Ctrl` and `0` | font as set |
| `Ctrl` and `E` | local echo on or off |
| `Ctrl` and `H` | shows what Paxon knows about the connection |

## Lists in the mailbox {#mailbox}

| Key | Effect |
|---|---|
| `F11` | to the last list, once more: back to the end |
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

You reach underlined letters with `Alt`: `Alt` and `F`, for example, opens the menu **File**. On macOS there is no such
thing.

## Folders and files {#files}

Paxon keeps everything you set in one folder:

| System | Folder |
|---|---|
| Linux | `~/.config/paxon` |
| Windows | `%APPDATA%\Paxon` |
| macOS | `~/Library/Application Support/Paxon` |

| File or folder in it | Contents |
|---|---|
| `paxon.toml` | callsigns, devices, channels, texts and everything that does not belong to the window |
| `client.toml` | look, sounds, notifications |
| `state.toml`, `client.state.toml` | remembered connections, window positions, entries used last |
| `paxon.toml.bak` | the settings before a conversion or an import |
| `Database` | the station database |
| `Station Keys` | the public PGP keys of the stations |
| `Sound` | the sounds |
| `Text Buffers` | the text of the consoles and the input lines you began |
| `Incomplete Files` | files begun that can be continued |
| `Backups` | what was there before a [backup](page:backup) was put back |
| `paxon.log`, `paxon-core.log` | the logs, with `.old` at the end the older one |

Received files are not here but in the folder for [received files](page:receive-files). Quit Paxon before you change anything in
these files.

::: warning
Your passwords and keys are in this folder too. Do not pass it on. For reporting a problem there is the
[diagnosis package](page:backup#diagnosis).
:::

## Starting Paxon with options {#command-line}

`paxon` understands on the command line:

| Option | Effect |
|---|---|
| `--config test.toml` | takes this settings file instead of the usual one, for a second callsign for example |
| `--lang EN` | starts in this language: `DE`, `EN`, `FR`, `ES`, `IT`, `PT` or `NL` |
| `--import-registry` | takes over the settings of [Paxon 3](page:from-paxon3) once more |
| `--import-reg old.reg` | takes them over from a file exported by the Registry Editor |
| `--version` | names the version and ends |

Every settings file has its own files beside it; with different ones Paxon can run twice at the same time. On the Mac the program is
in `Paxon.app/Contents/MacOS`.

## Paxon without a window {#core}

`paxon-core` is the part of Paxon that runs devices and connections. The window starts it by itself. You need it by hand only for
a computer without a screen:

| Option | Effect |
|---|---|
| `--config FILE` | takes this settings file |
| `--listen ADDRESS` | accepts windows of other computers there, on port 7040 unless named |
| `--foreground` | shows the log on the console too |
| `--install-service`, `--uninstall-service` | sets the core up as a service that starts with the computer, or removes it |
| `--service-status` | says whether the service is set up and runs |
| `--system`, `--user` | means the service of the computer or your own |
| `--take-data FILE` | hands the data of these settings to the service of the computer |
| `--setup-paxnet` | sets PaxNet up by questions |
| `--edit` | opens the settings in an editor and checks them before they apply |
| `--check` | checks the settings, changes nothing |
| `--list-devices` | names serial ports, modems and sound cards |
| `--status` | says how the running core does; with `--json` for programs |
| `--node CALLSIGN` | opens the prompt of PaxNet as its sysop |
| `--add-client NAME` | makes a key for another computer; with `--qr` as a QR code too |
| `--remove-client NAME`, `--clients` | takes a key back, lists them |
| `--relay URL` | sets the relay the core is reached through; `off` switches it off |
| `--backup FILE` | backs up; with `--with-texts` the texts too, with `--with-keys` passwords and keys too |
| `--restore FILE` | puts a backup back |
| `--diagnosis FILE` | writes a diagnosis package |
| `--install-update VERSION` | installs this version on Linux, `latest` the newest |
| `--version`, `--help` | names the version or all options |

For a whole computer without a screen there is a
[guide of its own](https://github.com/udvlp/Paxon-NT/blob/main/PAXNET.md).
