A connected station can ask Paxon questions even when you are not at the computer: it writes a line that begins with `//`,
and Paxon answers. That way it gets the description of your station, calls you with a sound or fetches a file, if you allow
it.

## What it looks like {#example}

On the left what the other station writes, on the right what happens:

```
//h                 the list of the commands allowed
//i                 your text about the station
//ri                it rings at your place
//r report.txt      the file is sent
//q                 your farewell, then the disconnect
```

Answers of Paxon begin with `<Paxon>:`. Upper or lower case does not matter, and every command can be abbreviated.

Paxon listens only to stations of the type **Terminal** or those whose type it does not know, not to mailboxes and
digipeaters. Otherwise a text in a mailbox could set off commands. You set the type in the
[station database](page:stations).

## The commands {#commands}

| Command | Short | Effect | At first |
|---|---|---|---|
| `//help` | `//h` | shows the commands allowed | on |
| `//info` | `//i` | sends your text about the station | on |
| `//news` | `//ne` | sends your text with news | on |
| `//name Anna` | `//n` | enters the name in your station database | on |
| `//echo text` | `//e` | sends the text back | on |
| `//rtt` | `//rt` | measures the time there and back | on |
| `//mheard` | `//mh` | shows the stations heard last | on |
| `//time` | `//ti` | shows date and time, also in UTC | on |
| `//uptime` | `//up` | shows how long Paxon has been running | on |
| `//ring` | `//ri` | calls you to your place with a sound | on |
| `//version` | `//v` | names the version of Paxon | on |
| `//comp on` | `//comp` | switches the compression of the connection on, `off` switches it off | on |
| `//sid` | `//sid` | sends the identification of the program | on |
| `//binmode` | `//bin` | shows or chooses the protocol for files: `didadit`, `autobin` | on |
| `//quit` | `//q` | sends your farewell and disconnects | on |
| `//disconnect` | `//dis` | disconnects at once | on |
| `//sys` | `//sys` | logs in as sysop, needed for `//delete` | on |
| `//dir` | `//dir` | lists your shared folder | off |
| `//cd folder` | `//cd` | changes the folder in it | off |
| `//read file` | `//r` | sends a file from it | off |
| `//delete file` | `//del` | deletes a file in it, only after `//sys` | off |
| `//cstatus` | `//cs` | shows your current connections | off |
| `//activity` | `//ac` | shows how long ago you typed something | off |

## Allowing and forbidding {#allow}

![The page “Remote” of the settings](scene:remote-commands)

*For everybody*
:   **Tools › Settings › Remote**: a check mark for each command.

*For one station*
:   **Tools › Stations**, choose the station, page **Remote**. What is there takes precedence. An entry without SSID can
    forbid commands for all SSIDs, but not allow them.

You write the texts for `//info`, `//news` and `//quit` under **Tools › Settings › Texts**.

## Sharing files {#files}

1. Pick a folder that holds only what everybody may read. At first it is “Paxon” in your documents.
2. Enter it under **Tools › Settings › Files** at **Remote**.
3. Allow `dir`, `cd` and `read`.

Nobody gets at files outside this folder.

## Deleting only with a login {#sysop}

`//delete` requires `//sys` first. You enter the password for it at the station that is to log in:
[Passwords](page:passwords#add), **Type** **Sysop**, **Method** `MD5`. The other side needs the same password.

Upon `//sys` Paxon sends ten random digits. The other side answers within five lines with the MD5 sum of these digits and
the password; a Paxon there does that by itself. After three wrong answers it is over until the next connection.

## Security {#security}

- Callsigns can be faked. Allow only what every station may do.
- The digits and the answer of `//sys` go openly over the air. Take a long password that you use nowhere else.
- If more than 100 packets are already waiting to be sent, Paxon passes over further commands.
