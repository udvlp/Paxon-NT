Connected stations control Paxon with lines beginning with `//`: they retrieve station information, ring the operator or access shared
files. Which commands are allowed can be set in general and per station.

## Examples {#example}

```
//h                 list of the commands allowed
//i                 station information
//ri                ring at your computer
//r report.txt      send a file
//q                 farewell text and disconnect
```

Answers begin with `<Paxon>:`. Case does not matter, and commands can be abbreviated.

Commands are only carried out for stations of the type **Terminal** and those of unknown type. With mailboxes and digipeaters they have
no effect, so that messages you read do not trigger commands. The type is set in the [station database](page:stations#general).

## Command overview {#commands}

| Command | Short | Effect | Preset |
|---|---|---|---|
| `//help` | `//h` | lists the commands allowed | on |
| `//info` | `//i` | sends the station information | on |
| `//news` | `//ne` | sends the news | on |
| `//name Anna` | `//n` | enters the name in the station database | on |
| `//echo text` | `//e` | sends the text back | on |
| `//rtt` | `//rt` | measures the round trip time (RTT) | on |
| `//mheard` | `//mh` | shows the ten stations heard last | on |
| `//time` | `//ti` | shows date and time, also in UTC | on |
| `//uptime` | `//up` | shows the uptime of the program | on |
| `//ring` | `//ri` | rings at the computer | on |
| `//version` | `//v` | shows the program version | on |
| `//comp on` | `//comp` | switches the [compression](page:remote-commands#compression) of the connection on, `off` switches it off | on |
| `//sid` | `//sid` | sends the program identification (SID) | on |
| `//binmode` | `//bin` | shows or selects the binary protocol: `didadit`, `autobin` | on |
| `//quit` | `//q` | sends the farewell text and disconnects | on |
| `//disconnect` | `//dis` | disconnects without the farewell text | on |
| `//sys` | `//sys` | sysop login, required for `//delete` | on |
| `//dir` | `//dir` | lists the shared folder | off |
| `//cd folder` | `//cd` | changes to a subfolder | off |
| `//read file` | `//r` | sends a file | off |
| `//delete file` | `//del` | deletes a file, only after `//sys` | off |
| `//cstatus` | `//cs` | shows the current connections | off |
| `//activity` | `//ac` | shows the time since the last input | off |

::: since 4.0.4074
If you have set up the connection yourself, `//echo` puts a `> ` before the text unless it begins with `//`. So a message you read in a
mailbox that is not recognized cannot give it a command.
:::

## Compression {#compression}

With `//comp on` you, too, can ask the remote station to compress every I frame from then on; Paxon then compresses its own as well.
`//comp off` ends it. The method is that of TNT and LinPac and saves about a third with text.

## Permissions {#allow}

![The page »Remote« of the settings](scene:remote-commands)

*In general*
:   **Tools › Settings › Remote**

*Per station*
:   **Tools › Stations**, page **Remote**, with precedence over the general setting. An entry without SSID can block commands for all
    SSIDs, but not allow them.

The texts for `//info`, `//news` and `//quit` are under **Tools › Settings › Texts**.

## File access {#files}

1. Set the shared folder under **Tools › Settings › Files** at **Remote**. The preset is »Paxon« in your documents folder.
2. Allow `dir`, `cd` and `read`, in general or for single stations.

Access is limited to this folder and its subfolders.

## Sysop login {#sysop}

`//delete` requires a login with `//sys`. The password is entered at the station that is to log in: [Passwords](page:passwords#add),
**Type** **Sysop**, **Method** `MD5`. The other side needs the same password.

Upon `//sys` Paxon sends a challenge of ten digits. The other side answers within five lines with the MD5 hash of digits and password;
Paxon computes it itself. After three failed attempts the login is blocked for this connection.

## Security {#security}

- AX.25 does not authenticate callsigns. Permissions per station therefore do not protect against a forged source callsign.
- Challenge and response of `//sys` can be read on the channel and allow offline attacks. Use a long password that serves this purpose
  only.
- With more than 100 frames in the transmit queue, Paxon ignores further commands.
