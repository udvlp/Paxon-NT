::: since 4.0.4069
PaxNet has a mailbox of its own. It is local: messages stay at the node, there is no store and forward. It is used as DieBox is. Another
mailbox can be [attached](page:paxnet-local) just as well, even beside it.
:::

## Access {#enter}

`MAILBOX` at the prompt of the node leads into the mailbox, short `M` or `MAIL`, and so does `BBS`. If it has an SSID of its own, a connect to that is enough, at the
prompt `C -7`.

```
=>mail

DB0XYZ Mailbox  Logins: 12
Hello Tom, last login 28.12.26 19:40
1 new message for you, 1 on boards

() DL1ABC de DB0XYZ>c

    #  Call   File    Nr. Date     @MBX   Bytes #LT Title
    1  DL2XYZ > ALL.....1 30.12.26 DB0XYZ  1204 090 New antenna
    2  DL2XYZ > DL1ABC..4 30.12.26 DB0XYZ   412 180 Meeting on Friday

() DL1ABC de DB0XYZ>r dl1abc 4
```

If mail is waiting, the node says so when you connect and, while you are at the prompt, with every new message:
`*** 1 new message for you, MAIL shows it`

- The first letter of a command is enough, `;` separates several commands in a line.
- An empty line ends a long output.
- Paxon recognizes the lists: messages can be [marked](page:mailbox#mark) in them.

## Reading {#read}

| Command | Effect |
|---|---|
| `CHECK` | what is new since the last `QUIT`, the newest first |
| `C 10`, `C 2-`, `C 3-7` | counted from the newest message, 50 lines at most |
| `C < antenna` | with this text in sender, board or title |
| `LIST` | messages to you, or on the current board |
| `L ALL 20-` | board ALL from number 20 |
| `L ALL < text` | with this text in sender or title; `L ALL + < text` searches the messages themselves |
| `READ` | all messages to you, or on the current board |
| `R ALL 12` | number 12 of the board ALL; with `+` behind it including all details, with `&2000` from byte 2000 |
| `DIR` | boards and how many days messages live there; `DIR ALL` shows the number of messages, `DIR INFO` the descriptions |

`LIST`, `READ` and `ERASE` make the board named the current one; it then stands in brackets in the prompt, and `R 3-5` is enough. Ranges are
`7`, `3-9`, `20-` and `-5`.

## Writing {#send}

| Command | Effect |
|---|---|
| `S DL1ABC Meeting on Friday` | `SEND`: personal message to DL1ABC |
| `S ALL New antenna` | message to everybody on the board ALL |
| `S ALL #7 Field day` | the same, for 7 days at most |
| `REPLY` | answer to the sender of the message read last; `REP ALL 12` answers that one |
| `ERASE` | deletes all messages to you, or your own on the current board; `E ALL 12` only this one |
| `UNERASE` | brings back what you have deleted since the mailbox was last tidied up |
| `T ALL 12 > SALE` | `TRANSFER`: moves a message of your own to another board or to a callsign |

Without a title the mailbox asks for it. The text ends with Ctrl+Z or a line with nothing but `***END`. It is not stored until the mailbox
says so: `Message stored: DL1ABC 4, 412 bytes.` If the connection fails before that, the message is lost.

In place of the text the mailbox takes a file with AutoBIN and hands it out the same way when it is read, see
[Sending files](page:send-files). `7Plus` goes as ordinary text.

::: warning
In the mailbox only the sender, the recipient and the sysop see a personal message. On the air it is sent in the clear, and nobody checks the
callsigns: nothing confidential belongs there.
:::

## Other commands {#others}

| Command | Effect |
|---|---|
| `NAME Tom` | name for the greeting |
| `USERS` | stations in the mailbox; `U DL2XYZ` shows the last login |
| `MSG DL2XYZ Hello` | a line to a station that is in the mailbox or at the prompt of the node |
| `INFO` | text of the operator |
| `HELP` | list of the commands; `H READ` explains one |
| `QUIT` | leaves the mailbox; everything counts as seen |
| `BYE` | leaves it too, but what is new stays new |

After a connect to the SSID of the mailbox `QUIT` and `BYE` disconnect, otherwise they lead back to the prompt of the node.

::: since 4.0.4070
| Command | Effect |
|---|---|
| `USERS *` | all connections of the node, as `USERS` at its prompt |
| `VERSION` | version of the node |
| `CONVERS 7` | leaves the mailbox as `QUIT` does and enters the [convers](page:convers), here on channel 7 |
| `WIDTH 60` | columns of your screen: the lists are cut to them |
| `CHARSET utf8` | character set of your screen, for the lines of `MSG`; messages stay as they were written |

These words count only written in full, and so do `EXIT` as `QUIT`, `TALK` as `MSG` and `WHO` as `USERS`; a `/` before them does no harm.
`WIDTH` and `CHARSET` hold for the [whole node](page:paxnet-visitor#others). The number may follow the letter at once: `R12`, `L5-9`,
`E3`.

The mailbox answers in the form of the [prompt](page:paxnet-visitor#prompt). `HELP` and the answer to an empty line show which letters
of a command are enough.
:::

## Setting up {#setup}

1. Choose **Tools › PaxNet** and the page **BBS**.
2. Tick **Switch the BBS on**.
3. Enter the boards.
4. Click **OK**.

![The page »BBS« with three boards](scene:mailbox-settings)

Each line is a board, `name [days] [S] description`:

| Line | Effect |
|---|---|
| `ALL 90 Everything for everybody` | messages stay for 90 days, which is also the default |
| `SYSOP 0 S From the sysop` | they stay for ever, and only the sysop writes there |

The name has up to 8 letters, digits, `-` and `_` and must not be a callsign. Users cannot create boards.

| Setting | Meaning |
|---|---|
| **SSID of its own** | SSID from the range of PaxNet that leads straight into the mailbox; the first one stays with the node. A station with `LOCAL` under the same SSID goes first |
| **Keep read messages**, **Keep unread messages** | days that personal messages stay, 0 = for ever |
| **Size of a message** | in kB, 1 to 1000 |
| **Messages per station and day** | what a station may write in 24 hours, 0 = any number |
| **Total size** | in MB; once it is reached, the mailbox takes nothing more |

PaxNet removes what has expired or been deleted every day after 4 o’clock. The number of messages is shown in the
[PaxNet status](page:paxnet-operation#status). A [beacon](page:beacon-aprs#variables) with the variable `%M` names the stations that have mail.

## Sysop {#sysop}

Whoever is logged in at the node as [sysop](page:paxnet-sysop) is so in the mailbox too; `SYSOP` logs in there as well. The sysop reads and
deletes everything.

| Command | Effect |
|---|---|
| `D USER` | users of the mailbox |
| `SETL ALL 3-5 #30` | `SETLIFETIME`: these messages stay for 30 days, with `#0` for ever |
| `KILL DL1ABC` | removes a station with all messages from and to it |

The boards are changed at the prompt of the node with `READ R` and `WRITE R`.

## Troubleshooting {#trouble}

`*** no such board`
:   There is no such board. `DIR` shows those there are.

`*** a local mailbox: nothing goes on to`
:   Behind the recipient there is `@` with another mailbox. Nothing is forwarded there, and nothing has been stored.

`*** the mailbox is full`
:   **Total size** has been reached.

The connect to the SSID of the mailbox leads to the prompt
:   The mailbox is switched off, or **SSID of its own** has another one.
