# What's new in Paxon NT

[Deutsch](CHANGELOG.de.md)

Paxon NT 4.0, the new Rust version of the packet-radio terminal: it looks like the old Paxon,
but now runs on Linux, macOS and Windows. Each release with its changes, the newest first, as
in the release notes on GitHub
(<https://github.com/udvlp/Paxon-NT/releases>).

## Paxon NT 4.0.4074 (Build 4074, 2027-01-02)

Changes since 4.0.4073.

- PaxNet: the sysop adds ports at the prompt with `ATTACH` and takes them away with `DETACH`, over the
  air too: AXUDP, AXIP, IPKISS, 6PACK, KISS, SRP, TNC7multi, PR430, AATiS modems, Direwolf and AGWPE.
  `ATTACH ?` lists the serial ports of the computer.
- PaxNet: changes on trial are kept with `COMMIT`, which replaces `OK`. `ROLLBACK` takes them back at
  once, and `PENDING` lists them with the time left.
- AXUDP user access: stations can be made to log in with callsign and password (properties of the
  device, page Login; off by default). Until its `LOGIN` a station has the prompt of PaxNet only: no
  connects onwards, no digipeating, no convers, no mailbox.
- PaxNet: when one side of a connect through the node goes away, the other one is held until it has the
  rest. What it sent meanwhile was acknowledged and lost before.
- TXDELAY, persistence, slot time and full duplex can be changed without ending connections, with
  `P T`, `P P` and `P W` of PaxNet too; with the soundmodem the transmit level as well. Only an AATiS
  modem and a TNC with IPKISS are still opened anew. Changed AX.25 parameters apply to existing
  connections too.
- Two devices on one radio channel no longer disturb each other: one answers, the other listens, and
  steps in when the first does not hear the remote station. There is nothing to set.
- TXTAIL is no setting any more and always 0; a value set before is ignored.
- 6PACK: a new device starts with a TXDELAY of 150 ms instead of 250 ms. Existing devices keep theirs.
- KISS: a template for the built-in TNC of the Kenwood TS-2000, not tried on the radio yet: reports are
  welcome.
- Sound cards, sound chips for the PTT and AATiS modems plugged in while the properties of a device are
  open appear in the list by themselves.
- On connections you have set up yourself, the answer to `//echo` begins with `> `, so that a mailbox
  does not take it for a command.
- Linux: the packages for 32-bit ARM run on Debian 12 and Raspberry Pi OS "bookworm" as well.

## Paxon NT 4.0.4073 (Build 4073, 2027-01-01)

Changes since 4.0.4072.

- Robust Packet: weaker packets are read. In noise the receiver gains 0.5 dB with R300 and 0.3 dB with
  R600: about -8.5 dB (in 3 kHz) are enough for R300 and -3 dB for R600. In the poor channel of
  ITU-R F.520 R300 loses half as many packets at -6 dB, and R600 a fifth fewer at 3 dB.
- Robust Packet: a transmitter that drifts, or a sound card whose clock is off, costs far fewer
  packets, long ones above all.
- Robust Packet: at the same peak power (PEP) your signal is another 0.3 dB better, for other programs
  and modems too as far as a simulation can tell, and it is narrower. The mean power rises to 3.5 dB
  below PEP (45 W at 100 W PEP): check that the ALC does not act and that the transmitter stands it.
- Robust Packet: noise alone hardly ever takes the channel for busy any more, and a packet is checked
  more strictly before it is passed on: in rare cases 4.0.4072 could hand over a wrong one.
- The figures are of a simulation; it has not been tried with WinRPR and modems by SCS yet: reports are
  welcome.
- PaxNet: with a command of your own named `M` the built-in mailbox can still be reached, as `MA`. The
  hint in the settings and the handbook say so now.

## Paxon NT 4.0.4072 (Build 4072, 2026-12-31)

Changes since 4.0.4071.

- Robust Packet: at the same peak power (PEP) your signal is 1.7 dB better with R300 and 1.3 dB with
  R600. Paxon cuts the peaks of the envelope harder, to 4 dB above the mean power, and the signal
  stays within its channel. At the same level the mean power is about 2 dB higher: check that the ALC
  does not act and that the transmitter stands it. These are figures of a simulation; it has not been
  tried with WinRPR and modems by SCS yet: reports are welcome.
- Robust Packet: long packets are read as far down as short ones. 4.0.4071 gave up many of them when
  the signal was weak, with R600 above all.
- Robust Packet: a packet that cannot be read no longer holds up the soundmodem for a second or more.
- Robust Packet: with the new signal Paxon recommends R600 from about -1 dB in noise on.
- Corrected: the gain with fading named for 4.0.4071 is that where a third to a half of the packets
  are lost. Where few are lost it is small.

## Paxon NT 4.0.4071 (Build 4071, 2026-12-31)

Changes since 4.0.4070.

- Robust Packet: Paxon decodes weak packets iteratively (turbo) and follows the phase of each carrier
  over all symbols. In noise it reads R300 and R600 2.5 dB further down than before: about -7.5 dB
  (in 3 kHz) are enough for R300 and -3 dB for R600. With fading the gain is about 2.5 dB for R300
  and 1.5 dB for R600. These are figures of a simulation (`crates/soundmodem/rpr.md`): reports from
  the air are welcome.
- Robust Packet: Paxon recommends R600 to the other station 1.5 dB earlier than before.
- Scripts and AI agents operate the running core: `paxon-core --mcp` speaks the Model Context
  Protocol, `paxon-core --api` JSON lines. They read the state, connect, exchange text and files and
  disconnect, under your own callsigns only and with at most ten connects and pings a minute.
- View › Waterfall shows your own transmission while the soundmodem sends, and its picture moves
  evenly.
- PaxNet: `MAILBOX`, for short `M`, leads into the mailbox. `MYCALL` is `MY` for short now, at every
  node: without a mailbox `M` is no command.
- PaxNet: a station that only announces itself as a FlexNet node counts as one once it has sent its
  init. Until then it gets the prompt, and makes room for others after a minute.
- AX.25: a station that is not ready to receive (`RNR`) is polled after 10 s, then less and less often.
  A link that is to end after its data ends when the station has taken nothing for 10 minutes.
- Linux and macOS: a serial port and a link to it (`/dev/serial/by-id/...`) are one port, for the PTT
  as well.
- Corrected: the list of the received files of a core on another computer is empty instead of an
  error as long as none has been received.

## Paxon NT 4.0.4070 (Build 4070, 2026-12-31)

Changes since 4.0.4069.

- PaxNet answers in one form at its prompt, in the convers and in the mailbox: messages begin with
  `*** `, in lower case and without a full stop, a syntax error reads `*** usage: ...`, an unknown
  word `*** unknown command XYZ, H for help`. There is an empty line before every prompt and around
  answers of several lines, and what comes unasked (`TALK`, new mail, a late answer of `FIND`)
  stands alone. Points in time read `24.12.26 14:05`, durations `5m`, `4h05m` or `3d04h`; the node
  takes its leave with `73 de DB0XYZ`.
- PaxNet: `HELP` writes the letters of each command that are enough in capitals (`MHeard`), in the
  convers `/help who` shows the lines about a command, and every command stands in its help.
- PaxNet takes the words of its other parts: `BYE`, `EXIT`, `MSG` and `WHO` at the prompt, also
  with a `/` before a command; `EXIT`, `TALK`, `WHO`, `VERSION`, `USERS *` and `CONVERS` in the
  mailbox, where `R12` reads as `R 12`; `/mail` leads from the convers straight into the mailbox,
  and a line that is only `quit` or `help` no longer goes to the channel. No shortened command
  means anything else than before.
- PaxNet: an empty line ends an answer at the prompt that is still going out. `WIDTH` and `CHARSET`
  (`/width`, `/charset` in the convers) hold for the whole node and are remembered for each
  callsign: on a screen of less than 80 columns the node breaks its answers at blanks, the lists of
  the mailbox are cut to the width, and the lines of `TALK` and `MSG` arrive in the character set
  of whoever reads them.
- PaxNet with FlexNet: when a route fails, destinations no longer go in circles, and the other
  route is taken sooner. Links with many repetitions or frequent failures cost more, a link to
  FlexNet no longer counts as dear for long after a failure, and bad news goes first. A connect
  request that goes in circles, or whose link fails during the setup, takes another route once.
- The window of Paxon also runs in a desktop browser, with nothing to install: desktop.paxon.app. It
  reaches the core on the radio computer through a relay and needs an access line of that computer.
  For phones there is Paxon Remote.
- Add in the settings of the devices describes the kind of device selected: which TNCs, modems and
  programs it is for, and what it requires. The kinds KISS and Direwolf are now called KISS serial
  and KISS over TCP, as the latter reaches every program and TNC with KISS over TCP.
- Devices can be dragged to another place in their list.
- The soundmodem has Robust Packet for HF, R300 and R600, as the modems by SCS do: AX.25 on eight
  carriers with an error correction that still works well below the noise. Both speeds are
  received, and connections choose the faster one by themselves where reception allows it. Not yet
  tried with a modem by SCS. AFSK with 300 baud is gone: a soundmodem set to it goes on with R300.
- Soundmodem: at 1200 baud, 2200 Hz can go out up to 12 dB louder or quieter than 1200 Hz, for
  transceivers whose microphone socket attenuates the higher tone.
- View › Waterfall shows the spectrum of what the soundmodem records over time, with marks where its
  signal lies: to tune the transceiver by, above all with Robust Packet.
- With several computers in the list of the menu bar, the dialog Connect offers the stations and
  callsigns used last on the computer the window works with. The list kept so far goes to the
  computer Paxon works with at the first start.
- The buttons of the devices in the settings stand in one row below the list, which has become
  wider for it.
- Screen readers read and operate the window and all dialogs: on Linux through AT-SPI, on macOS
  through VoiceOver, on Windows through UI Automation. While Paxon is in front, new text of the
  channel shown is read aloud. The window in the browser cannot be read this way.
- The letters of the program's font stand at even distances in the browser and wherever text is
  smoothed in grey, as in `mm` or `bt`.
- The fields for texts in the settings, of a station and of PaxNet wrap long lines; what is sent keeps
  the line ends as entered. The texts of PaxNet no longer lose the blank lines at their end.
- The windows draw only what has changed; the settings appear faster in the dark design at a high
  scale.
- Corrected: the classic font of the consoles at 300 % on a display at 300 % and more no longer ends
  Paxon. Enter in the open list of a combo box keeps what was typed. A selection ends when the mouse
  button is released over a bar. Controls that are disabled while they have the focus take no more
  input. On Linux, text copied in a dialog remains after the dialog is closed.
- The window gets the last lines of every channel first and the older ones after them: through a relay
  all channels have their text within seconds.
- Window and core compress longer messages before they encrypt them: through a relay the text of the
  consoles is there sooner after connecting. Both need this version, with an older one all goes as
  before.
- Window and core tell a relay their name and version, release builds with a seal: the relay tells
  forks and other builds from releases in its log. It turns nobody away for it.

## Paxon NT 4.0.4069 (Build 4069, 2026-12-30)

Changes since 4.0.4068.

- PaxNet has a mailbox of its own, used as DieBox is: `MAIL` or `BBS` at the prompt, or an SSID of
  its own, leads to personal messages and boards. It is local, nothing is forwarded, and only the
  sender, the addressee and the sysop see a personal message. Files go by AutoBIN. It is off by
  default: Tools › PaxNet, page BBS. It has not been tried over the air yet: reports are welcome.
- The node tells a station of new mail when it connects and at the prompt; `%M` in the text of a
  beacon names the callsigns mail waits for. File › Backup can take the messages along.
- The terminal recognizes the mailbox of PaxNet, with the keys for its lists, and the node behind it.
- Convers: 25 minutes after the last line of your own Paxon sends an empty one, which nobody sees, so
  that the node or server does not disconnect you for being idle. Not in the chat of BPQ.
- Convers: servers that write no colon behind the callsigns are recognized, and your own lines are
  shown the same way.
- Stations: a changed type counts at once, for a connection there is as well.

## Paxon NT 4.0.4068 (Build 4068, 2026-12-29)

Changes since 4.0.4067.

- PACTOR modems by SCS are a kind of device of their own, `SCS PACTOR/PR`, under Tools › Settings ›
  Devices: PTC-II, DR-7x00 and DR-9400. Paxon recognizes the type and offers PACTOR and packet as
  radio channels; the dialog sets the modulation and the TX delay of the packet port of the DR modems.
  A modem set up as Hostmode keeps working. The DR modems have not been tried with Paxon yet:
  reports are welcome.
- Hostmode modems in the network, such as the DR-9400: enter the address with the port instead of
  the serial port, for example `pxdragon-lan:3000`.
- On opening an SCS modem, Paxon switches its PTC-II compatibility off (`PTCC 0`) without saving that.
  A program that needs it, such as AirMail, finds it again once the modem has been switched off and on.

## Paxon NT 4.0.4067 (Build 4067, 2026-12-29)

Changes since 4.0.4066.

- Extensions: an additional modem can be a program of its own. Copy its folder into the folder
  `extensions` beside the settings, and it is offered as a device under Tools › Settings › Devices.
  Use only extensions from sources you trust: the program runs with the rights of Paxon.
- Winlink: Paxon answers the login at an RMS gateway (`Login [718]:`) with the password of the station.
  Enter it under Tools › Stations, page Passwords, with the new method Winlink.
- PaxNet: a UI frame that the node passes on takes the port named by a number in its path, and reaches
  a neighbour of the settings on its port also while the link to it is down.
- PaxNet: a FlexNet neighbour found by itself is told of the node first and called 5 seconds later.
  FlexNet could take the first call for that of a user.
- File transfers: the message at the end names the file, at both stations (Didadit, AutoBin, YAPP,
  7Plus, GoText).
- Settings that could not be read are reported once, no longer at every start, when the window works
  with a core on another computer.

## Paxon NT 4.0.4066 (Build 4066, 2026-12-29)

Changes since 4.0.4065.

- Tools › Settings › Devices › Check shows, without sending, what is wrong with a device and what to
  do about it: whether the TNC answers, the level of the soundmodem, a channel that never gets free,
  damaged frames, the stations heard and the air time. `paxon-core --check --ports` does the same
  without a window.
- PaxNet gives access over TNCs in host mode and PC/FlexNet too: stations connect to the node there
  and reach stations on the channel from the prompt. These channels are switched off at first. Not yet
  tried with a TNC or PC/FlexNet; reports are welcome.
- The question whether to look for new versions stands in a band above the console, no longer in a
  dialog at the start.
- Convers: the text of a message always begins after 10 characters, in the lines that follow too.
- Service of the computer: set up again, Paxon asks whether its old data stay or are replaced. It
  keeps the key for the relay, so that other computers find it again. On Linux, a core that hangs is
  started anew.
- Security: a key taken back takes effect at once, also for a computer that is connected. Files with
  keys can no longer be sent to other computers or stations, and a station that claims a reconnect
  unasked no longer gets the password of the station on the way.
- AX.25 2.2: a connection with a window of more than 7 frames uses all of it. Several rare errors with
  a DAMA master, after an FRMR and after a restart of the core are gone.
- PaxNet: two sysops who monitor on one frequency no longer feed each other with frames. A convers
  server that hangs is called again.
- Several windows on one core no longer take back each other's changes to devices, stations and
  beacons. A file uploaded for a station goes to that connection only.
- TNCs on Linux and macOS: a serial port that hangs or goes away is opened again and no longer blocks
  the device. A PTT that fails no longer ends the soundmodem.
- Receiving files: the console tells why a file could not be created or written. A full disk no longer
  ends the core on Linux and macOS.
- Dialogs that open by themselves no longer take the keyboard from another program. The mouse wheel
  scrolls the open list of a combo box, and a maximized window stays maximized when the scale of its
  screen changes.
- Windows: notifications come again after Explorer has started anew. A setup that cannot replace a
  file ends and starts the service again, instead of leaving the file out.
- Linux: updates of `paxon-core` take less time on small computers and wait while another program
  installs. An AppImage can no longer be set up as the service of the computer, which never started.
- A backup is written completely before the first file is replaced when it is restored.
- TNC7multi: TX delay and level are confirmed with the TNC.
- The manual recommends 6PACK before KISS for TNCs that know both.

## Paxon NT 4.0.4065 (Build 4065, 2026-12-28)

Changes since 4.0.4064.

- Tools › Ping sends five TEST frames to a station, without a connection, and shows how long each
  took to come back; also in the context menu of the stations heard. Many older stations do not
  know TEST and stay silent.
- The connect dialog can be resized and keeps its size.
- PaxNet: the sysop sees with `MODE` whether a port works, and for how long it has been down;
  `RESET port` starts one anew, for a TNC that hangs. `P P` sets the persistence and `P W` the slot
  time.
- PaxNet: more commands for the sysop: `PING`, `CAL` to calibrate a port, `TALK *` for a line to
  everyone on the node, and `STAT R` to reset the counters.
- PaxNet: for all visitors, `TALK` sends a line to another visitor, `PARMS *` shows how many frames
  the links on each port had to repeat, and `LINKS *` the last times of the links to the
  neighbours. `T` alone now stands for `TALK`, as with FlexNet; `TRACE` is `TR`.
- AX.25: connections with stations that send in long bursts, LinBPQ for example, no longer break
  off on a disturbed channel because of an acknowledgement at the wrong time. A connect from both
  sides at once with AX.25 2.2 and 2.0 works.
- Paxon remembers for 30 days which stations do not know AX.25 2.2 and calls them in the old way
  at once.
- KISS: a TNC with ACKMODE, the NinoTNC for example, tells when a frame has gone out, if this is
  switched on in its settings. The KISS server for other programs knows ACKMODE too. Not yet tried
  with a TNC; reports are welcome.
- TNC7multi: the settings are sent one by one and at least twice, as a changed TX delay and
  modulation had no effect. Not yet confirmed with the TNC; reports are welcome.

## Paxon NT 4.0.4064 (Build 4064, 2026-12-28)

Changes since 4.0.4063.

- The columns of a list move by dragging their headers, and Paxon remembers the order. The mouse
  pointer shows where the width of a column can be changed.
- The mouse wheel on a combo box takes effect, in View › Transceiver on the mode and the transmit
  power for example. Before, only the entry shown changed.
- PaxNet: `FIND` finds the way to a node further away by itself, as `CONNECT` does; before, such a
  search reached nobody. With a node after the callsign, `FIND DL2ABC DB0ABC`, it searches there
  only.
- PaxNet names itself `pax-4.0` in the convers. The links to partners over AX.25 are only set up anew
  after an update when this name changes, so with this version once more.
- The button for a new version says "Core" when it updates a core. The buttons for adding, removing
  and moving have thin blue symbols.

## Paxon NT 4.0.4063 (Build 4063, 2026-12-28)

Changes since 4.0.4062.

- View › Transceiver tunes a PR430 or a Quansheng UV-K5 while it runs: frequency, shift, mode and
  transmit power, with the frequency the device confirms, S meter, DCD and TX. Before a change that
  ends connections Paxon asks. A change of these values in the settings no longer opens the device
  again either.
- The window has memories, recalled with a double click or Alt and 1 to 9. One with a station tunes
  the device and connects as soon as it has confirmed the frequency. Not yet tried with the devices
  themselves; reports are welcome.
- A new version of Paxon shows as a button in the menu bar, left of the core switcher, instead of a
  question. A click downloads and installs it. The same button updates a core on another computer
  that is older than the window.
- PaxNet: `HELP` with a command explains it, `HELP CONNECT` for example.
- PaxNet: a local station with the sign `@` is tested regularly, `LINKS` shows its time. Callers of a
  station that does not answer get the prompt sooner, over AXUDP after about 4 seconds, no longer
  after 20.
- PaxNet: the convers links stand in the same columns of `LINKS` as the others.
- Linux: without a locale, or with C or POSIX, Paxon starts in English without asking for the
  language.

## Paxon NT 4.0.4062 (Build 4062, 2026-12-28)

Changes since 4.0.4061.

- The TNC7multi of IfD Güttner is a kind of device, with its switch in the position for FlexNet:
  Paxon runs layer 2 and sets the modem of the TNC, on every system and without the maker's driver.
  Not yet tried with the TNC itself; reports are welcome.
- Tools › Stations opens with the station of the connection on the active channel selected. If it
  has no entry, Add starts with its callsign filled in.
- PaxNet: the neighbours take FlexNet's signs for stations without a link test, `$` for one that
  everybody sees and `#` for one that only the sysop sees in `LINKS`, `DESTINATIONS` and `FIND`.
- Connections through a relay or `wss://`, serial ports, named pipes and the AATiS modem wait for
  their data instead of looking for it every few milliseconds: less load while nothing happens,
  and no delay before the next look.
- A core that starts again after a crash is no longer taken for the crashed one, which could keep
  the window from reaching it.

## Paxon NT 4.0.4061 (Build 4061, 2026-12-27)

Changes since 4.0.4060.

- Reachable from other computers in the core switcher opens for a core on another computer too: its
  network address, its relay, the KISS and AGWPE servers and the computers with access. Paxon asks
  before a change that would shut this window out.
- The connect dialog opens with the station selected, so that typing replaces it.
- Linux: installing an update from the window no longer ends with an unexpected error when the
  terminal Paxon was started from has been closed. The update to this version may still show it: end
  Paxon and start it again.
- macOS: the list of the serial ports no longer has the system's own (Bluetooth-Incoming-Port,
  debug-console), and every other port once, as `/dev/cu.*`, no longer as `/dev/tty.*` too.
- `paxon-core --self-update` installs the newest release through the core that runs, as a service
  without administrator rights of your own.
- PaxNet: `FIND` with an SSID goes on searching when only the callsign is in the convers, which
  knows no SSIDs.

## Paxon NT 4.0.4060 (Build 4060, 2026-12-27)

Changes since 4.0.4059.

- PaxNet: commands of the operator's own at the prompt connect to a station, `DX` to the DX cluster
  or `M` to the mailbox (Tools › PaxNet, page Commands; the sysop: `WRITE M`).
- PaxNet, sysop: `MONITOR` (or `TRACE`) shows the frames of the ports at the prompt, all of them or
  those of some ports and callsigns.
- PaxNet: `FIND` looks among the connections, the convers and the destinations first, and names the
  digipeater the station is at or when it was heard last. An empty line ends the search, and
  `SETSEARCH` shows its ways. Searches of other nodes are passed on.
- PaxNet: `PARMS` and `MODE` show the whole name of a port, `VERSION` the system as well. Visitors
  without traffic are no longer disconnected unless a time is set.
- PaxNet: after a restart the connections go on also if a device has been removed or added, and the
  settings of PaxNet know an AXUDP device again that has got another name.
- Convers: personal text, width and character set of the visitors are kept for good. After an update
  the links to other servers are set up anew, so that the partners see the new version.
- A station can have a language of its own for the texts Paxon sends it (Tools › Stations).
- The windows of the settings and of PaxNet keep their size, and that of PaxNet can be made larger.
- `paxon-core --setup-core` asks how windows on other computers reach the core, in the same network
  or over a relay, and sets the service up. `--version` names the system.
- Settings › Advanced › Experiments switches on functions still on trial. The first: a radio port is
  lent to the Paxon on another computer. Not tried with real transceivers yet.
- Portuguese: the words of the hams in Portugal, in the program and the handbook.

## Paxon NT 4.0.4059 (Build 4059, 2026-12-26)

Changes since 4.0.4058.

- PaxNet lists its links and ports by port number: `LINKS`, `PARMS` and View › PaxNet Status,
  however they stand in the settings.
- PaxNet, sysop: a neighbour is removed as it is entered, `L - 2 DB0ABC`, and `RESET 2 DB0ABC` sets
  up its link anew. With a colon, `2:DB0ABC`, all three work as well.

## Paxon NT 4.0.4058 (Build 4058, 2026-12-26)

Changes since 4.0.4057.

- New device AXUDP user access: users reach PaxNet over the Internet or HAMNET from any address,
  without the sysop entering them. Paxon remembers for each callsign where it last sent from. AXUDP
  devices with a fixed remote station can use the same UDP port. Frames between the users also go
  directly if you want. Callsigns are not verified. Not yet tried with users from the Internet.
- Every device can have a name, as AXUDP devices already could. It is shown after the status in the
  device list and with the radio channel in the dialog Connect.
- The manual is there in all seven languages. Info › Manual opens it, F1 in a dialog the page about
  it, and errors at the start offer theirs.
- IPKISS is tried with a TNC4E, SRP with TNC2 and TNC3S.
- Several devices on one serial port: a new one takes baud rate and handshake from the others and
  the next free number; a change applies to all. Before, a second device with another baud rate was
  refused.
- Connection › Beacon always opens the list of beacons, also while it is empty.
- French, Spanish, Italian, Portuguese and Dutch texts revised: consistent terms and forms of
  address.
- Blanks at the end of a full line no longer scroll wrapped text sideways.
- Tabs are as wide as their captions at every display scale.

## Paxon NT 4.0.4057 (Build 4057, 2026-12-26)

Changes since 4.0.4056.

- Other programs, such as those for APRS, use Paxon's radio channels beside Paxon: a KISS server
  over TCP and an AGWPE server, switched on in Reachable from other computers, for this computer
  only or for the local network. Over AGWPE programs also read the monitor, connect to stations and
  are called, under callsigns of their own. Neither protocol has a password; "Only these addresses"
  names the computers that may use a server. Over hostmode TNCs and FlexNet, connections and UI
  frames with text work. Not yet tried with real programs.
- There is a manual now, in English and German: <https://paxon.app/en/manual/>
- The beacons of PaxNet and the one of Connection › Beacon are one list, where each is switched on
  and off and changed. A beacon can go on after a new start, and its text can have the time, the
  date, the version and the first line of a file. The page Beacons of the PaxNet settings is gone,
  its beacons are taken over.
- PaxNet on a Raspberry Pi or a server without a desktop: `paxon-core --setup-paxnet` sets it up by
  questions, `--edit` changes the settings and looks them over, `--check` finds mistakes in them,
  `--status` shows the ports, neighbours and visitors, `--node` opens the prompt, `--list-devices`
  names the serial ports, modems and sound cards. `PAXNET.md` leads from the package to the running
  node, and the Linux packages have a man page.
- New device IPKISS: a TNC4e on the network, a device for each of its radio ports, over AXUDP or
  AXIP. Not yet tried with a real TNC.
- Soundmodem: Calibrate sends mark, space or alternating tones for a minute, at 9600 baud also a bit
  error test, whose errors the page Reception of another station with Paxon NT counts.
- Settings › Devices has a button that starts and stops calibrating, in place of the context menu
  of the list.
- Beacons and other UI frames that have waited a minute for a free channel are no longer sent
  (soundmodem, AATiS, 6PACK, PR430).
- AXUDP also reads datagrams of version 2; the list of stations heard shows the level and quality
  they carry.
- The monitor and Follow connection show the messages of FlexNet nodes in words, their
  destinations in columns.
- PaxNet tells its neighbours the highest SSID of its settings, also when Paxon has it as a callsign
  of its own.
- A system service whose settings file cannot be read ends and leaves the file as it is, instead of
  running on without devices.
- Dialogs: controls stand on common lines, narrower scroll bars, smaller arrows in combo boxes,
  panels with a plain frame, and more room beside the text of buttons. The focus rectangle shows
  only while the keyboard is used.

## Paxon NT 4.0.4056 (Build 4056, 2026-12-26)

Changes since 4.0.4055.

- PaxNet keeps its connections across a short restart (up to 15 minutes), for an update say:
  visitors, neighbours, circuits and the convers go on where they were. Convers partners over TCP
  are called again. The program that ends must know this already, so it works from the update after
  this one on.
- New device AXIP: AX.25 straight in IP packets (protocol 93), without UDP, for nodes that still
  speak it. It needs special rights: administrator rights on Windows, `CAP_NET_RAW` on Linux, root
  on macOS (see the README). Not yet tried with other programs.
- New device SRP, the Serial Ring Protocol, whose master (X)NET calls SRPM: several TNCs in a
  ring on one serial port, with up to 16 radio ports. Not yet tried with a real TNC.
- PaxNet: anything typed during "link setup..." gives the connect up, not only an empty line, as
  with FlexNet and (X)NET.
- PaxNet has an icon, and while it is set up a button in the command bar that opens its settings.
- Convers: a station with several logins stands in the lists once, each channel once, with its
  oldest login.
- Convers: a partner may have its port before it with a blank as well, as a neighbour has
  (`4 DB0ABC-5`); such a line was never connected.
- The settings of PaxNet name the syntax of neighbours, convers partners, beacons and blocked
  stations below the field instead of in its label.
- Fields, lists, combo boxes and buttons have frames of one grey, group boxes and tabs of another,
  easier to see than before; the pages of tabs no longer look as if they had a second frame at the
  right and bottom.
- Linux: the AppImage starts on systems without `libxkbcommon-x11` and the like as well.

## Paxon NT 4.0.4055 (Build 4055, 2026-12-25)

Changes since 4.0.4054.

- A window on a core on another computer has the number of channels of that core from the start.
  It kept the number set on its own computer, so that with ten channels it could show nine, and
  with nine eight. The same goes for the number of lines the consoles keep.

## Paxon NT 4.0.4054 (Build 4054, 2026-12-25)

Changes since 4.0.4053.

- macOS: files can be chosen again in the dialogs that open one (Send files, sounds, Restore);
  they were all greyed out. "All files" also works when a file is saved.
- The send dialog takes files dropped on it, on every system.
- View › Link inspector opens a window for each channel, which stays with its channel when
  another one becomes the active one, so that several links can be watched at a time.
- PaxNet greets with its name and version, "PaxNet 4.0.4054", and your greeting follows on the
  same line. The callsign is no longer in it: write it into the greeting (Tools › PaxNet › Texts)
  if it is to show.
- PaxNet: a sysop also enters partners of the convers in the convers itself: `/links DB0XYZ` adds
  one, `/links - DB0XYZ` takes it out.
- PaxNet: `C -12` at the prompt connects to the callsign of the node with this SSID, as with
  FlexNet.
- PaxNet has run on the air, with links to FlexNet and (X)NET.
- The dialogs of devices on a serial port (KISS, 6PACK, PR430, hostmode, the PTT of the
  soundmodem) list a port as soon as it is plugged in. The PTT of the soundmodem offers the ports
  of the computer the core runs on.

## Paxon NT 4.0.4053 (Build 4053, 2026-12-25)

Changes since 4.0.4052.

- PaxNet has a convers, a conference in channels with the protocol of ppconvers: `CONVERS
  [channel]` at the prompt leads into it, `/help` lists its commands, `/quit` leads back. Partners
  entered in Tools › PaxNet › Convers join it with those of other nodes, over radio or over TCP
  on the Internet; each side enters the other. Tried with conversd-saupp and (X)NET, not yet on
  the air.
- PaxNet: the sysop sees and changes all settings but the password at the prompt, over the air,
  with the commands of FlexNet (`MY`, `L`, `P`, `MODE`, `WRITE`; `H` lists them). What could shut
  the sysop out goes back after 10 minutes unless it is kept with `OK` over a new connection.
- PaxNet: one of its SSIDs can be a station on a port, a BBS for example (neighbour `2 DB0XYZ-8
  LOCAL`): a connect to DB0XYZ-8 reaches the BBS from everywhere, and PaxNet itself while the BBS
  does not answer.
- PaxNet: `L` shows the link time to an (X)NET neighbour at once, not only after some minutes.
- PaxNet: a changed number of a port shows at the prompt (`P`) without starting Paxon again.
- The message "No port for UI frames selected." no longer comes although a destination is set.
- The update installs the version that is the newest when you say yes, also if it came out while
  the question was open.
- View › PaxNet is now PaxNet Status, and Tools › PaxNet says "Switch on PaxNet".
- Dialogs: more room between check boxes, and texts that were cut off at some display scales fit.

## Paxon NT 4.0.4052 (Build 4052, 2026-12-25)

Changes since 4.0.4051.

- PaxNet: a connect to or through a higher SSID of a FlexNet neighbour (say DB0ABC-1 of the
  neighbour DB0ABC) works. PaxNet put the neighbour's callsign into the path as well, and (X)NET
  sends such a connect back.
- PaxNet: the ports have numbers of your choice (Tools › PaxNet › Channels), the same in PaxNet
  and, while it runs, in the monitor. Neighbours, beacons and the other lines that name a port
  follow a change.
- PaxNet: a channel can be only for PaxNet, not for Paxon. It is no longer offered for connects
  and beacons of your own, and your callsigns take no direct connects there.
- While PaxNet is switched on, Paxon goes on running after the last window is closed, so that the
  links to the neighbours stay up.
- PaxNet is off until you switch it on in Tools › PaxNet.
- PaxNet: a station heard directly stays reachable when a digipeater repeats its frames.
- DAMA: a disconnect waits for the master's poll, however late it comes.
- The status bar no longer shows from which computer another window has sent.

## Paxon NT 4.0.4051 (Build 4051, 2026-12-25)

Changes since 4.0.4050.

- PaxNet, a node (digipeater) in Paxon, with a callsign of its own: Tools › PaxNet sets it up and
  switches it on. Stations connect to it or through it, also from one radio channel to another;
  at its prompt they connect onwards and ask for stations heard, users and your texts. It sends
  beacons, blocks stations and lets a sysop log in from outside. Not yet tried on the air.
- PaxNet links with other nodes over FlexNet and NET/ROM (with INP3), so that far destinations
  are reached by their callsign alone. Tried over AXUDP with (X)NET 1.39, LinBPQ and FlexNet32.
- PaxNet can be DAMA master on a channel (not yet tried with a real TNC), and channels on one
  transmitter take turns.
- View › PaxNet lists the neighbours, destinations and connections of the node; you visit it
  yourself through the channel "PaxNet" of the connect dialog.
- AXUDP: several devices can use the same local UDP port, one for each partner.
- AXUDP: own connects use AX.25 2.0 now: with an offer of 2.2 a connect through a FlexNet node
  took seconds longer. 2.2 is still accepted from stations that offer it; the port's parameters
  can switch the offer on again.

## Paxon NT 4.0.4050 (Build 4050, 2026-12-24)

Changes since 4.0.4049.

- Windows: several long frames at once reach a TNC or transceiver with a USB port of its own
  once. The Quansheng UV-K5 with the 6PACK firmware got them again and again for up to ten
  seconds and sent them as often, from three frames of 256 bytes on; then the port failed.
- PR430: a new device starts with a TXDELAY of 60 ms; devices already set up keep theirs.

## Paxon NT 4.0.4049 (Build 4049, 2026-12-24)

Changes since 4.0.4048.

- YAPP: files are sent and received with it, also with checksums (YappC). A file that was cut
  off goes on where it stopped, if the other station can do that.
- Send files: the dialog tells how long the files take, makes pictures smaller with a preview,
  takes a picture from the clipboard, and sends files as ZIP where that makes them smaller.
- 7Plus: when an `.err` file comes back for a file sent, Paxon writes the correction file and asks
  whether to send it. Not yet tried with the original 7PLUS.
- Connection › Beacon sends a text as UI frame, once or every 1 to 1440 minutes, also as APRS
  position from a locator or coordinates. A mark in the menu bar shows a beacon that repeats; it
  never starts again by itself.
- File › Backup puts settings, station database, sounds and PGP keys into one ZIP file, passwords
  and keys only encrypted, and restores them, on another computer too. A diagnosis package
  without passwords and keys can be made there as well.
- Notifications of the system while Paxon is not in front: a station connects or rings, if you
  like also received text, disconnects and file transfers (Settings › Sounds).
- Compression of the text on a connection, as TNT and LinPac have it: `//COMP ON` and `//COMP OFF`.
- New remote commands `//time`, `//uptime` and `//activity` (how long ago you last sent
  something; off until you allow it), and a connect text of its own while no window is connected
  to the core (Settings › Texts, "Connect text (away)").
- Soundmodem: PTT over CI-V for Icom transceivers, so that an IC-705 needs its USB cable only. The
  left or right channel of the sound card can be chosen, and several modems can share one card:
  two transceivers, or 1200 and 9600 baud at the same time on one. Neither has been tried with
  real transceivers yet.
- Monitor: APRS shows the decimals of `!DAO!`, status and radio of Mic-E stations, power, antenna
  and range, telemetry, and the sentences of GPS receivers.
- BPQ nodes are recognized by their prompt, and their chat (BPQChatServer) as a convers, with the
  echo as the server writes it.
- The window "Device status" is gone: the devices' symbol in the menu bar opens Settings ›
  Devices, also without any device. The device list there shows how the soundmodems receive, and
  its context menu calibrates a 6PACK TNC or a PR430. A device added shows its settings at once.
- Linux packages (.deb, .rpm, Arch): from this version on, the window installs new versions
  itself, after asking for the password (`pkexec`).
- The device Kernel-AX.25 (Linux) is removed: it had never been tried on a real interface. One in
  the settings is left out, with a message.

## Paxon NT 4.0.4048 (Build 4048, 2026-12-24)

Changes since 4.0.4047.

- Stations heard: while the monitor is the active channel (F12), the area below it lists them
  with the time, the radio channel, the path, the number of frames and, with the soundmodem,
  level and quality of the last one. A double click opens the connect dialog. Other stations
  get the last ten with `//mheard`.
- View › Follow connection (also in the monitor's context menu) reads along a connection of
  others: the text of both stations in order, frames sent again only once, missing ones marked.
- Monitor: it names other protocols (NET/ROM, FlexNet, IP, ...) and shows what NET/ROM and
  FlexNet nodes tell each other as readable lines. A filter (Settings › Monitor) shows only the
  frames of certain callsigns or of one radio channel. File › Record monitor writes the frames
  of all radio channels into a file for Wireshark (pcapng). Text in UTF-8 is no longer shown as
  BIN.
- New device AGWPE: the AGW Packet Engine, or another program with its TCP interface. Only raw
  frames go through it, layer 2 stays in Paxon NT. Not yet tried with a real server.
- KISS TNCs: a checksum on the serial line can be chosen (SMACK, or that of RMNC and FlexNet).
  The page KISS mode switches a TNC into KISS and back, with templates for a TNC2 and the
  Kenwood TH-D72, TM-D710, TH-D74 and TH-D75 (untested with the radios so far).
- Soundmodem: the page Reception of its settings shows the level of the recording, whether the
  channel is busy, and the frames received, corrected and damaged. Short FX.25 blocks are built
  as Dire Wolf builds them, so that both correct each other's; Paxon NT up to 4.0.4047 cannot
  correct those of this version.
- Fewer needless repetitions with the soundmodem, AATiS, 6PACK and PR430: the timer rests while
  frames wait for a free channel, and of several waiting acknowledgements only the last one goes
  out. A second final no longer sends the whole burst again.
- A sound card that has stopped without an error no longer keeps the transmitter keyed. Frames
  handed over before a device closes, such as the disconnect, still go out.
- A port, PTT or USB modem that is missing at the start, or a TNC that takes nothing, is tried
  again every 5 seconds instead of ending the device.
- Passwords: another station could get stored passwords of others by having the program send a
  login line with `//echo`. Only a line you enter yourself opens the way for one now.
- Remote commands: text of another program, such as its help, no longer counts as a command, at
  most 20 a minute are answered, and stations that end their lines with CR LF are understood.
- Message lists of BPQMail and FBB are recognized too, and marked messages are read and killed
  by their numbers.
- File transfers: many corrections for AutoBIN, DIDADIT (with OpenBCM among others) and 7Plus.
  The rest of a cancelled file no longer appears as text, a file counts as sent once all of it
  is acknowledged, and parts of two versions of a 7Plus file are kept apart.
- A caller is no longer taken for a mailbox, node or convers because of single words in its
  first line.
- APRS: snowfall, reply-acks and the wind of compressed weather reports are shown.
- AXUDP: the device list says when datagrams of the other station are dropped for a wrong
  checksum.
- Windows setup: it ends a running Paxon and its core by itself, keeps settings and links, and
  starts them again afterwards. The text of the language selection is no longer cut off.
- With several windows on one core, a window always hears that the core has ended.

## Paxon NT 4.0.4047 (Build 4047, 2026-12-22)

Changes since 4.0.4046.

- The number of channels is right with several windows on one core. A window could go on
  showing 8 channels with 10 in its settings, whatever was entered, and a change could be
  refused because another window gave the core's new number back as a change of its own.
- The device status window can be made wider: the column with the state grows with it, and
  the window keeps its size.
- Monitor: the lines sent from its input line (UI frames, such as a beacon) stay there across
  a restart, the last 20 of them.
- Debian and Ubuntu packages: apt no longer removes `paxon` when only `paxon-core` is updated.
  With 4.0.4046 or older installed the old rule applies once more: install both packages of
  this version in one command.
- The core's log names the settings it takes from a window, with channels and lines.

## Paxon NT 4.0.4046 (Build 4046, 2026-12-22)

Changes since 4.0.4045.

- PR430: the Quansheng UV-K5 V3 with its 6PACK firmware works as this device, on 2 m too
  (144 to 146 MHz); the shift of 0.6 MHz used there can be chosen.
- Windows: Reachable from other computers opens at once. Paxon stood still before the dialog
  came, for a console that Windows opened unseen (longer with Windows Terminal as the default
  terminal).

## Paxon NT 4.0.4045 (Build 4045, 2026-12-22)

Changes since 4.0.4044.

- Windows: the update no longer comes to nothing while a core of this computer goes on in the
  background (Running without a window, or the window works with a core on another computer):
  that core ends with its connections kept, and runs again after the update. The setup asks it
  to also when an earlier version starts the update. If Paxon still runs somewhere after a
  minute, the setup says so and starts Paxon again, instead of ending without a word.
- The core needs less memory with many channels and console lines (40 channels of 10,000 lines
  with a window connected: 101 instead of 217 MB on Linux). A window fetches the text of the
  consoles two channels at a time, that of the active channel first.
- Another core with more channels than the one before: the text of the channels it has more
  shows, they stayed empty. The consoles no longer show the text of the core before until that
  of the new one has come.

## Paxon NT 4.0.4044 (Build 4044, 2026-12-22)

Changes since 4.0.4043.

- Settings of a core on another computer: OK no longer starts its devices again after the
  Devices page was open, which ended their connections. The window had taken devices it did
  not know yet for not ready; the same could happen after another window added a device.
- Settings › Files with a core on another computer: the folders shown are those of the core's
  computer, no longer this one's, and a folder is taken in the form that computer uses
  (`/Users/...` typed in a window on Windows). The folders in effect show once the core has
  this version too; an older one leaves them empty where its defaults apply.
- Files on a core on another computer, when choosing a folder for the settings: Default folder
  goes back to the default, the button to choose a folder shows its whole text, and the list
  names the folder of the received files and the home folder. The button "Places" is gone:
  Parent folder leads there from `/` or a drive.
- Core as a service: where its account has no Downloads folder (Linux), received files go to
  the folder `received` in its data folder, no longer beside its settings, and no folder of
  the settings can be the one they are in. A station could have sent a file named as that of
  the clients' keys there. Files received so far stay where they are.
- `paxon-core --config` with the file of the clients' keys (`paxon-clients.toml`) says which
  file it takes instead of writing the keys where no core reads them.

## Paxon NT 4.0.4043 (Build 4043, 2026-12-21)

Changes since 4.0.4042.

- Console: a right click beside the selected text keeps the selection, so that Copy in the
  context menu still finds it; without a selection the right click places the caret as before.
- Typing while a console has the focus goes to the input line, which takes the focus; on the
  lines of a mailbox list R, E and Space still mark the messages.
- Core without a window: a key added as root for the service
  (`sudo paxon-core --config /var/lib/paxon/paxon.toml --add-client NAME`) stays readable by
  the service, which said "The other computer does not know this key" before. Settings
  written as root keep their owner as well.

## Paxon NT 4.0.4042 (Build 4042, 2026-12-21)

Changes since 4.0.4041.

- macOS: the file dialogs (saving a channel to a text file, choosing a folder, sending files)
  no longer end in "Unexpected error … another event is currently being handled" when the
  core sends something while they are open.
- macOS: logging out, restarting or shutting down keeps the window's place and size, the
  panels and the history, as Quit does.
- Portuguese: a node is called "Node", as hams in Portugal say, instead of "Nó".

## Paxon NT 4.0.4041 (Build 4041, 2026-12-21)

Changes since 4.0.4040.

- New: 32-bit ARM Linux (armv7), as `.deb` for Debian armhf from Debian 13 / Raspberry Pi OS
  trixie on and as `.tar.gz`.
- Reachable from other computers › Running without a window is one choice of four: Paxon runs
  only while a window is open, on after closing until you log off, from your login (your
  service) or from the computer's start (the computer's service). The page shows how Paxon
  runs now and what each choice means; OK or Apply sets up the service chosen and removes the
  one before.
- macOS: Quit (⌘Q, the app menu or the Dock) keeps the window's place and size, the panels and
  the history, as closing the window does; before, Paxon opened as it was saved last.
- The status bar shows the own call, the other station and its type before the link fields.
  It no longer shows the core (the core switcher tells a switch, File › Files on … how far
  a download is) nor the effective baud rate (the link inspector does); the file pane has the
  room.
- A node's `*** starting convers` makes the station a convers, the node's prompt `=>` makes it
  the node again.
- Tabs in multi-line text fields reach to the next tab stop, as in Windows, and lines wrap
  after them.
- Dragging a scroll bar thumb that fills its track no longer jumps to the start.
- Paxon Remote can send the text blocks of the function keys; the core also serves the app in
  the protocol version before its own.

## Paxon NT 4.0.4040 (Build 4040, 2026-12-21)

Changes since 4.0.4039.

- Reachable from other computers (at the right end of the menu bar) chooses between this
  computer only and the local network, applies at once and shows the addresses other
  computers reach Paxon at; the relay is a check box. Allowed computers are listed with when
  they connected last; Allow a computer shows the new computer's access line as a QR code and
  as text to copy. A key's name is found in any case.
- Add another computer takes an access line from the clipboard and tries the connection with
  OK: reached, the computer goes into the list under the name it tells and Paxon switches to
  it; not reached, the dialog says why. The single fields are under By hand. Manage › Change
  access gives a computer a new access without removing it.
- A lost connection to the other computer shows a band over the consoles after a few seconds,
  with Try now and Work on this computer; lines typed meanwhile stay in the input line. When
  the other computer's Paxon ends, the window stays open and connects again once it is back.
- A computer not reached at the start, one that no longer knows this computer or runs another
  version is always asked about, never silently replaced by this computer's Paxon; an older
  one can be updated from here, also without a service.
- The core switcher's hint tells how Paxon runs there (as a service, in the background or with
  the window), for how long, how many windows work with it and how others reach it; this
  computer is marked "(local)" and host names are in lower case. Ctrl with the key left of 1
  opens the core switcher.
- Closing the window with connections up asks whether Paxon goes on running in the
  background, exits or stays.
- A failed start says why and offers help: try again, open the log or the download page, or
  update this program to the other computer's version.
- A core whose listening address is not there yet starts for this computer alone and keeps
  trying, instead of not starting.
- Convers: the local echo shows the own text as `<call>: text`, wrapped by words as the
  server shows the others'; the server's status lines (`***`) come in the colour of the status
  messages, as Settings › Display › Output calls the local messages now.
- Ctrl+0 sets the console font back to 100 % instead of sending text block 10.
- Dialogs have the main window's grey around their controls and a lighter grey on tab pages,
  with even room around labels, controls, frames and buttons.
- Upper and lower case edits keep ß and the ligatures as Windows does.
- The relay dialog links to the public relay's privacy policy.

## Paxon NT 4.0.4039 (Build 4039, 2026-12-20)

Changes since 4.0.4038.

- The window has the system's frame again on every system, with the program's icon. The core
  switcher (a computer symbol and the core's short name, with the list of cores) and the
  devices' symbol (a click opens View › Device status) sit at the right end of the menu bar;
  the status bar no longer shows the devices.
- The channel active when Paxon ends is active again at the next start.
- Linux on X11: the main window no longer grows by its frame at every start.
- Linux on Wayland (GNOME): a dialog of a fixed size keeps its size; the colour dialog lost its
  OK and Cancel buttons under the title bar's height.
- Windows: the setup and the uninstaller run silently (`/S`) wait up to a minute for a running
  Paxon and then end with exit code 2, instead of asking a question nobody sees.

## Paxon NT 4.0.4038 (Build 4038, 2026-12-20)

Changes since 4.0.4034 (the pre-releases 4.0.4035 to 4.0.4037 are included).

**Window and core**

- Window and core are two programs: every package carries the core `paxon-core` (ports,
  connections, transfers) beside the window `paxon`. The window starts the core and talks to
  it over WebSockets; on Linux the .deb, .rpm and Arch packages come as `paxon` and
  `paxon-core`, which installs without a desktop (e.g. on a Raspberry Pi). On Windows and
  macOS both programs are small starters of one shared library (setup 7.6 to 5.8 MB).
- The title bar names the core the window works with (a computer symbol and its short name)
  and opens a list of cores: this computer's, the favourites on other computers to go over
  to, Add another computer, Reachable from other computers and Manage (rename, reorder,
  remove). Windows 7 and 8 show the list as File › Core. The status bar shows the devices
  only where the window has no title bar of its own.
- Add another computer: a core on another computer, given by its access line (pasted in or
  read from a picture of its QR code) or by address, key name and key, and a short name; with
  OK the window goes over to it without a restart, and the input lines written ahead are kept
  per core. Port 7040 when an address names none.
- Reachable from other computers › Access: the address at which other computers reach the
  core, a relay for a core behind NAT (the public relay `wss://relay.paxon.app` is preset; the
  address is tried first, then the relay), and a key for each client with its access line
  `paxon://connect?...` and QR code (without a window: `paxon-core --add-client <name> --qr`).
  Keys are 25 letters and digits in five groups of five.
- Reachable from other computers › Running without a window: the core in the background after
  the window, more windows on the same core, the core as a service and Stop core. The service
  (Windows service or logon task, systemd units, launchd agent; also
  `paxon-core --install-service`, and "Set up Paxon Core as a service" in the Windows setup,
  `/SERVICE`) runs for the computer or for the user; a system service takes over the settings,
  the station database, the journals and the texts, and a window with the default settings
  uses its core before it starts its own. macOS 13 and later show it in System Settings ›
  General › Login Items.
- A broken connection to the core resumes where it was; a core that has gone, or that its
  service updated or restarted, is connected again. One core per data folder; a window stops
  only an older core of its computer and asks for an update when the core is newer.
- A core on another computer older than the window is offered an update to the window's
  version in the list of cores; the core of the Linux packages and the Windows service install
  it through a helper with administrator rights, an AppImage or the macOS app replace
  themselves.
- Files across computers: a file sent through a core on another computer is uploaded there
  first; File › Files on ‹computer› fetches what that core received; the folders of the
  settings are chosen on the core's computer, whose settings name it in their title.
- Settings › Devices offers the kinds of device and serial ports of the core's system (Kernel
  AX.25 for a core on Linux, FlexNet for one on Windows).
- Several windows on one core: settings and stations changed in one window are taken over by
  the others; a change made from settings another window has changed since is refused with
  that window's name. Text sent from another window names its computer in the status bar.
- Each window can have a language of its own beside the core's (Tools › Language, also for
  the texts sent to stations); states and errors are shown in the window's language.
- The settings are split into the core's (`paxon.toml`, `state.toml`) and the window's
  (`client.toml`, `client.state.toml`); the first save moves the values and keeps the old file
  as `paxon.toml.bak`.
- Security: the core blocks an address for a while after failed handshakes, a new key for a
  client's name ends the session with the old key, uploads go to a folder per connection, and
  keys are never sent to a client or over the air. On Windows the system service keeps its
  data in a folder only administrators may change, and an update installs a setup only if its
  signature is by the publisher of the installed program.
- A core running as a service logs its start, end, errors and refused connections to the
  Windows event log and the macOS unified log. A window whose key the core refuses says so in
  the title bar; a window that finds no core says why in its own message box.

**Look**

- Own title bar with the program icon, "Paxon NT" and the version; Windows 10 and 11 keep snap
  layouts and the system's window buttons, macOS its traffic lights, Linux draws the whole
  frame. The main window around the consoles is a light grey.
- New images in the command bar and the menus, the channel buttons, the console gutter
  (Connected and Disconnected as a green and a red lamp), the station list, the device state
  and the buttons, drawn sharp at every display scale.
- The Connect and Send file dialogs show no pictures and are smaller by the space they took.
  Stations: the header line has room for its text, and the Firewall and Own sound check boxes
  sit on their group's frame line.
- Linux on X11 without `Xft.dpi`: the window is drawn at 100 %, as GTK and Qt programs are,
  no longer at 200 % on laptops with small, dense screens; `paxon.log` names the scale and
  where it came from.
- Ctrl+Tab changes the pages of the outermost tab control, also from a page with tabs of its
  own; the settings pages follow a wider dialog. A window opened behind another one starts
  without the focus. A long word in a wrapped text (a path) is broken where the line is full.

**Packet radio**

- The send wizard sends files with 7Plus and GoText too; large files are split into parts and
  the station database is written without holding up the core.
- "connected to" changes the path only after "***" or a node's prompt, not in a help text.
- Windows: serial KISS, 6PACK and PR430 ports no longer hold a frame to be sent for up to
  100 ms while the port is being read.
- A device that cannot start its threads reports an error on its port instead of ending the
  core; a soundmodem that cannot start its PTT release does not open, rather than leaving the
  transmitter keyed.
- Journal lines are broken at 4096 bytes, and a damaged journal slot loses only its line.
- Station database: entries whose key is no valid callsign are left out on loading and
  reported, the file is kept; a damaged Delphi database is reported instead of being imported
  as empty. Every window hears that the core could not check it.
- A field in upper case takes a letter whose upper case is longer (ß → SS) whole or not at all
  at its maximum length.

**Releases**

- Every file of a release has GitHub's build provenance attestation
  (`gh attestation verify <file> --repo udvlp/Paxon-NT`).
- The relay `paxon-relay` has a version and releases of its own (tags `relay-v…`), for running
  it yourself: a Linux archive with its systemd unit; a browser at / gets a page with its
  version.
- `paxon --version` and `paxon-core --version` name the release with its build.

## Paxon NT 4.0.4034 (Build 4034, 2026-12-18)

- Back from a node on the way ("*** reconnected to"), a password prompt of that node is answered
  also when that line names the node with a different SSID or without one.
- Inside, the window and the core (ports, connections, transfers) move apart, as a step
  towards running them as separate programs:
  - The core builds the devices of the ports and the transfers of the files to send.
  - The window keeps its own copy of the station database; the core holds the database,
    writes it after each change and reports when writing fails.
  - The settings of the transfers, remote commands and texts go to the core.
  - The core looks for the serial ports, modems, sound cards and AX.25 interfaces that the
    device dialogs list.
  - The core keeps the list of connections of the remote command //cstatus.

## Paxon NT 4.0.4033 (Build 4033, 2026-12-18)

- The status bar shows the station type of the active connection (Digi, Mailbox, Convers,
  Terminal, Cluster), as recognized or as set in the station database.
- Soundmodem on macOS: Paxon NT asks for access to the microphone and may record; without a
  recording device the soundmodem says so.
- Settings › Devices › Soundmodem lists each sound card once on Linux instead of once for every
  ALSA device of it.
- A password prompt that follows a node's prompt without a line end (RMNC, FlexNet) is answered.
- Text boxes with several lines: the scroll bars work, and the text wraps clear of them.
- A program error in a dialog closes that dialog; Paxon NT keeps running.
- The releases no longer contain a Flatpak and a Snap; on Linux take the .deb, the .rpm, the Arch
  package or the AppImage.

## Paxon NT 4.0.4032 (Build 4032, 2026-12-17)

- New device Soundmodem (experimental, not yet tried on the air): the sound card as the modem,
  with no other program, on Windows, macOS and Linux. 300 baud AFSK (1600/1800 Hz), 1200 baud
  AFSK (1200/2200 Hz) and 9600 baud FSK after G3RUH; recording and playing device, transmit
  level, and the PTT: none (VOX), RTS or DTR of a serial port, or a GPIO pin of a USB sound
  chip of the CM108 family. On the WA8LMF TNC Test CD the 1200 baud demodulator decodes 1036
  frames of track 1 and 1017 of track 2. Forward error correction (Settings › Devices ›
  Soundmodem › Error correction): frames go as plain AX.25, as FX.25 (still read by AX.25
  stations) or as IL2P, with or without its CRC; the soundmodem receives all of them at once.
- FlexNet on a 64-bit Windows: when `flxapi32.dll` needs administrator rights that Paxon NT
  lacks, Paxon NT starts its helper once more with them (one UAC prompt), and keeps running
  without them itself. A DLL that is not found names the paths tried, with the system's reason.
- Settings › Devices › Add lists every kind of device without scrolling.
- A list view cell whose text is cut off shows the whole text as a hint under the mouse.

## Paxon NT 4.0.4031 (Build 4031, 2026-12-16)

- Dialogs and menus use Segoe UI 9, the font of Windows 11. Where the system has no Segoe UI
  (macOS, Linux), Paxon NT brings Selawik, Microsoft's open stand-in of the same measures; the
  Linux packages no longer carry Wine's Tahoma.
- More room between stacked check boxes and radio buttons; the settings dialog widens until
  its tabs fit in one row.
- With display scaling (125 % to 200 %) the letters are spaced as Windows spaces them, without
  gaps a pixel too wide between some of them.
- The menu Help is now Info: Website opens paxon.app, then Check for updates and About.
  Stations moved to Tools, before Language; Repair database is gone.
- The status bar fields F and M have room for "dama" and for a MaxFrame up to 127.
- The text kept in the input line of a channel that was not active at the start shows its end
  when you switch to it; it looked empty until you typed something.
- Text sent from the input line stays marked as sent when the settings are confirmed.
- The station identification (SID) and //version name the release with its build
  (Paxon-4.0.4031 instead of Paxon-4.0.0).

## Paxon NT 4.0.4030 (Build 4030, 2026-12-16)

- Edit › Find (Ctrl+F) searches the console of the active channel: all matches get a yellow
  background while the dialog is open, it counts them, and Find next (also Ctrl+G) selects
  one after the other, upwards or downwards, optionally matching case. A match wrapped over
  the line end is found too.
- View › Link inspector shows how the link of the active channel works: the path, charts of
  the last five minutes (throughput, unacknowledged frames against MaxFrame, T1 and SRTT,
  repeated frames and tries) and counters of the I frames sent, repeated and received, the
  REJ frames and the bytes. Hostmode TNCs and FlexNet do layer 2 themselves: there it shows
  what the device reports.
- Copied console text goes on over lines wrapped at the line end: a wrapped line is no longer
  split by a line break.
- A disabled AXUDP device shows its name after "Disabled" too.

## Paxon NT 4.0.4029 (Build 4029, 2026-12-16)

- AXUDP devices can have a name (Settings › Devices › Properties, optional). It stands after
  the device's status ("Ready - DB0XYZ") and names the channel in the connect dialog ("AXUDP
  DB0XYZ"); a new name needs no restart of the device. Without a name the connect dialog shows
  the other station's address as before.
- The device list and the device status window show the other station's address ("host:port")
  of an AXUDP device under Parameters, no longer after its status.

## Paxon NT 4.0.4028 (Build 4028, 2026-12-15)

- Web addresses in the consoles (`http://`, `https://` and `www.`) are underlined and open in
  the default browser with a click; the mouse shows the hand over them. Dragging over one still
  selects its text. An address wrapped at the end of a console line is one address in both
  lines, also after a restart.

## Paxon NT 4.0.4027 (Build 4027, 2026-12-15)

- Devices can be switched off and on again with the check box in front of each device
  (Settings › Devices, effective with Apply). A switched-off device closes its port and leaves
  it alone until it is switched on again, so devices on the same serial port can be tried one
  after the other; it shows as "Disabled", keeps its port number and its saved connections,
  and is not started with the program.

## Paxon NT 4.0.4026 (Build 4026, 2026-12-15)

- Dark mode (Settings › Display › Appearance: like the system, light or dark). Colours are
  turned dark by their perceived lightness, so a dark blue becomes a light blue; vivid colours
  stay as they are, as do pictures, icons and the colours you chose; consoles turn dark only on
  a light background. The window frames follow, the system's setting also when it changes.
- Console font size: Ctrl+Plus and Ctrl+Minus or Ctrl+mouse wheel.
- The main window flashes in the taskbar for an incoming connect while Paxon NT is not the
  active program (for an outgoing one only while it is minimized).
- Wayland: dialogs belong to their main window, modal ones are modal dialogs of it.
- Input lines: of the text not yet sent, at most the last 20 lines are kept across a restart,
  and the caret stands in an empty line after them.
- Station database: without a station selected, its texts, sounds and remote commands cannot
  be set.
- Disabled drop-down lists and up-down buttons are drawn light, like disabled buttons.

## Paxon NT 4.0.4025 (Build 4025, 2026-12-15)

- Monitor: APRS frames are shown as one readable line in place of their text (position with
  locator, course, speed and altitude, messages, acknowledgements, bulletins, objects, status,
  weather and forwarded frames), in the program's language.
- Kernel-AX.25 (experimental, not yet tried on a real interface): an AX.25 interface of the
  Linux kernel (`ax0` of `kissattach`, `sp0`, `bpq0`, …) as a device (Settings › Devices ›
  Add, Linux only). Layer 2 stays Paxon NT's; other programs on the interface share
  the radio and show in the monitor. Needs `CAP_NET_RAW` (`sudo setcap cap_net_raw+ep
  /usr/bin/paxon`).
- macOS: the Mac's text keys in edits and the input line: Option+Left/Right by word,
  Option+Backspace deletes a word, Cmd+Left/Right to the line ends, Cmd+Up/Down to the text
  ends, Cmd+Backspace to the line start.
- Display scaling above 100 %: labels and message boxes wrap by the width their text is drawn
  with, so no line or letter is cut off, and the caret stands between the characters.
- Tools › Language: OK is enabled at once.

## Paxon NT 4.0.4024 (Build 4024, 2026-12-15)

- Dutch as a program language (Tools › Language), with a Dutch installer on Windows.
- Input lines: only the paragraphs not yet sent are kept across a restart, and the caret stands
  at their end.
- macOS: the disk image opens as a window with Paxon, Applications and an arrow between them;
  the app in it keeps no Finder information, so strict signature checks pass.

## Paxon NT 4.0.4023 (Build 4023, 2026-12-14)

- Hostmode TNCs on Windows: RTS now stays on instead of following the data. With the old
  setting Windows' serial driver could hang on closing the port after a long run: the program
  could not be ended, not even in the Task Manager, and the port stayed taken until Windows
  restarted. The steps of ending the program are written to paxon.log.
- Languages: after a change of language under Tools › Language the device states (status
  bar, Settings › Devices, device status) are shown in the new language at once.

## Paxon NT 4.0.4022 (Build 4022, 2026-12-14)

- Languages: changing from Portuguese to another language under Tools › Language no longer
  ends in an "Unexpected error".

## Paxon NT 4.0.4021 (Build 4021, 2026-12-14)

- Languages: Portuguese (European), chosen under Tools › Language; the installer speaks it
  too.
- Translations: English, French, Spanish, Italian and Portuguese checked against the German
  original; wrong meanings, untranslated texts, misspellings and differing terms corrected.
- Dialogs: fields and buttons are wider where translated texts did not fit, so that they need
  no abbreviations (password, baud rate, colour dialog, station list, PR430 shift, Files page).
- Linux: on X11 the main window opens where it was closed; window managers that place new
  windows themselves now keep its stored position.

## Paxon NT 4.0.4020 (Build 4020, 2026-12-14)

- Windows 7: a setup and a zip for Windows 7 SP1 and later (32 bit). Installed with the
  setup the program updates itself; an installed Delphi Paxon stays beside it.
- Help › About shows the processor architecture after the version (x64, x86, arm64).
- Settings: the texts, remote commands and sounds pages show their lists again; no "Own sound"
  check box lies over the caption of the sound group.
- Linux: the main window keeps its size; on X11 it no longer grows by its frame at every
  start, on Wayland the size is stored without a position.
- Sounds: if the system's default output cannot be opened as such (Windows 7), the device
  that is the default now plays them.
- Serial ports: writes no longer wait for the device on Windows, so a slow TNC does not hold
  up the program. On closing, what is still queued gets a second to go out and the rest is
  dropped, as in Paxon 3.19: the program ends and frees the port after a long run too.

## Paxon NT 4.0.4019 (Build 4019, 2026-12-14)

- Languages: Spanish and Italian, chosen under Tools › Language; the installer speaks them
  too.
- AX.25 2.2: modulo 128 with SABME, XID negotiation of the link parameters, SREJ and
  segmented frames. A station that answers SABME with DM or FRMR is connected with AX.25
  2.0. The AX.25 page of a device sets the version (2.0, accept 2.2, connect with 2.2), the
  maxframe of modulo 128 and the shortest link outage (@L).
- AX.25: crossed SABM and DISC, TEST and XID frames, an unsolicited DM and a reset that keeps
  the data waiting are handled as AX.25 2.2 says. An old I frame sent again (our
  acknowledgement was lost) is acknowledged with RR instead of REJ, so that the other station
  does not send everything after it again.
- Files page: switches to decode received 7Plus files and to delete their parts afterwards.
- Station database: the station type of a call applies only to the call with that SSID; SSID 0
  takes that of the call without SSID.
- Status bar: "dama" only for a DAMA link, a short T1 (AXUDP) as F1; captions stay inside
  their pane and the file name pane grows up to 270 pixels as in Paxon 3.
- Menus: Alt+Tab no longer puts the menu bar into menu mode; open menus close when Paxon
  loses the focus.

## Paxon NT 4.0.4018 (Build 4018, 2026-12-13)

- 7Plus: received files are decoded as soon as all parts are there, following the 7PLUS 2.25
  sources: lines with one wrong character are repaired, the parts are deleted afterwards,
  missing or damaged lines give an `.err` file for the sender, and the correction file
  (`.cor`) completes the file once it is received. Received files go to the Downloads folder.
- Umlauts: connections send Latin-1 (Windows-1252) unless Connection › Character set says
  UTF-8 or Automatic. Received umlauts are recognised in Latin-1 and UTF-8 whatever is set.
- Linux: the auto-update of an AppImage named as its release gives the new one its new name,
  so that the name tells the version.

## Paxon NT 4.0.4017 (Build 4017, 2026-12-13)

- Umlauts: received text is read character by character, as UTF-8 where the bytes form a
  UTF-8 character, else as Windows-1252 as before, so that Latin-1 and UTF-8 stations both
  show their umlauts. A station that writes UTF-8 gets UTF-8 back. Connection › Character set
  (Automatic, Latin-1, UTF-8) fixes it for a connection. The DOS umlauts are gone.
- Own callsigns: a connect takes an SSID no other connection uses first, so that two paths
  to the same station no longer meet with the same callsign. A new own callsign gets all
  SSIDs.
- Digipeaters: "*** connected to" counts after any own line, so that shortcuts of a node
  such as "mail" lead on to the mailbox and its functions.
- DAMA: AATiS, 6PACK and PR430 answer a poll at once, without waiting for a free channel.
- Linux: the AppImage adds its menu entry and icon for the user, so that GNOME shows its
  icon.

## Paxon NT 4.0.4016 (Build 4016, 2026-12-13)

- AATiS AS296/AS607: when several frames go out together (an I frame with the answer to a
  DAMA poll, say), all of them reach the air again; in 4.0.4015 only the first one did.
  Reading and sending use handles of their own, so that neither waits for the other; the
  device status shows the modem's firmware version.
- 6PACK and multi-port KISS TNCs: several devices share one serial port, one for each TNC
  number or KISS port, so that for instance both modems of a TNC3S can be used.
- Linux: the windows show the program's icon in the task bar also when it runs as an
  AppImage.
- Input lines: text written ahead and not yet sent is kept when the program is closed and
  started again.
- Windows: a window at the edge of the screen or snapped there keeps its place on the next
  start.
- Message boxes: no line is cut off at a display scale of 175 %.

## Paxon NT 4.0.4015 (Build 4015, 2026-12-13)

- New program icon.
- Timestamp (Settings, General): the time of day to the millisecond in front of every monitor
  line and date and time at the end of "Connected to" and "Disconnected from".
- AATiS AS296/AS607: frames go out at once. Before, reading the modem could hold up sending,
  above all on Linux and slow computers, so that answers to a DAMA master came late and
  several of them together.
- KISS, 6PACK, PR430 and AATiS: the frames of one transmission go to the device together and
  wait for a free channel once.
- Direwolf: Paxon NT can start Direwolf on this computer when it does not run, with its
  program and configuration file. Direwolf or an AATiS modem missing when the port opens no
  longer leaves the port in error; it comes up once the device is there.
- DAMA: as digipeater, the master's frames and the answer of the station it polls through us
  go out at once. Answers of a connection that ends while the master holds the channel are no
  longer lost.
- AX.25: data received just before a disconnect or link failure is shown; fewer needless
  polls on slow paths; a connection whose disconnect gets no answer ends after the set number
  of tries.
- Host mode: a disconnect after the data waits until all of it has gone to the TNC; data of
  connections kept at the end of the program reaches the TNC.
- Modern console font: "Paxon Modern", the same font file as in the Delphi version of Paxon,
  with its alternate characters.

## Paxon NT 4.0.4014 (Build 4014, 2026-12-13)

- Faster recovery after a lost frame: when a frame from the other station is missing, Paxon NT
  now always asks for it again with REJ. Before, an I frame or a poll of its own going out at
  the same time could take the place of the REJ, and the other station repeated the frame only
  after its own timeout. This also holds on a channel controlled by a DAMA master.
- When Paxon NT cannot take more received data, it tells the other station at once (RNR)
  instead of only with its next acknowledgement.
- When it can take data again while it is waiting for the answer to its own poll, it no longer
  polls a second time; only one poll may be outstanding.
- DAMA: Paxon NT no longer sends on a channel controlled by a DAMA master without being polled,
  also not with a second connection on the same port or after a poll it did not have to answer.
  Its own frames that the master has not got are sent again also when the master polls with
  data of its own. A disconnect whose answer was lost is repeated at once instead of after
  3 minutes, and other connections on the port no longer fail while they wait for the master.
- Timeouts on a radio channel of unknown speed (KISS, 6PACK, Direwolf) no longer shrink to a
  fraction of a second, which made Paxon NT poll far too often.

## Paxon NT 4.0.4013 (Build 4013, 2026-12-12)

- The icons are always the true-colour ones; the option "Show icons in truecolor" is
  gone from Settings › Advanced, as in Paxon 3.14.
- Message boxes break lines where the texts do.

## Paxon NT 4.0.4012 (Build 4012, 2026-12-12)

- DAMA: Paxon NT works as a DAMA slave the way FlexNet does. While a DAMA master controls the
  channel, it sends only when the master polls, sends no polls of its own, and tells KISS,
  6PACK, PR430 and AATiS devices to send as soon as the channel is free.
- Fewer link failures: a link now fails after N2 tries only when the other station has not
  answered for a while. That time is the new parameter @L, 90 s by default; @L 0 behaves as
  before. Short fades at 9600 baud or over AXUDP no longer end links. Frames that arrive out of
  order are kept even when several are missing in between.
- T2 follows the speed of the radio channel. On a channel of known speed it is at least the air
  time of the next frame; on KISS, 6PACK and Direwolf Paxon NT measures the speed. The other
  station now gets one acknowledgement for a whole burst instead of one per frame.
- T1 starts only once the frames handed to the device can have been sent. At 1200 baud with
  large MaxFrame values, long bursts are no longer repeated before they have gone out.
- New versions: at its first start Paxon NT asks whether it may look for new versions; if you
  agree, it asks GitHub at every start and then every hour (Settings › Advanced, Help › Check
  for Updates). Installed with the Windows installer, as the macOS app or as an AppImage, it
  downloads a new version on request, checks it against the release's checksums and installs
  it. This release is the first that can do so: updates work from the next one on.
- The modern console font uses the alternate forms of IBM Plex Mono for ß (no longer like a B),
  g, l and #.
- All dialog texts fit with Wine's Tahoma, the font of the Linux packages: wider labels and
  columns, a wider settings dialog. "Add device" shows all eight kinds without scrolling.

## Paxon NT 4.0.4011 (Build 4011, 2026-12-12)

- New device: the AATiS USB modems AS296 and AS607 (9600 and 4800 baud FSK, 1200 baud AFSK and
  the two satellite modes), without a driver. Paxon NT sets mode and TXDELAY and does layer 2
  and the channel access itself; on Linux the packages install a udev rule for the modem.
- New device: the PR430 transceiver, as its FlexNet driver `pr430.dll` drives it.
  Frequency, shift, mode and transmit power are set in the device settings, frequency and mode
  are shown in the status; the device status calibrates it.
- New device: Direwolf (and other programs that offer KISS over TCP), default
  `localhost:8001`. The status shows Direwolf's version; while Direwolf does not run, Paxon NT
  tries to connect every 5 seconds.
- 6PACK works as the FlexNet driver `6pack.dll`: a ring of up to seven TNCs (the TNC's number
  in the KISS port field), keepalive, frames only after their announcement, and calibration
  from the context menu of the device status.

## Paxon NT 4.0.4010 (Build 4010, 2026-12-12)

- New console font IBM Plex Mono, on by default; Settings › Display › "Modern font" switches
  back to Paxon's own font.
- Text is smoothed as the system smooths it: ClearType (with its contrast) on Windows, the
  desktop's setting on Linux, grey on macOS.
- Windows at 125 % or 150 %: the classic console font is smoothed as in Paxon 3 instead of
  enlarged by whole pixels, so its strokes are evenly wide again.
- A double click in a console selects the word under the mouse.
- Toolbars: icons no longer jump under the mouse, neighbouring buttons keep a pixel apart, a
  wrapped toolbar no longer shows an empty row; a scroll bar no longer stays pressed.
- Transfers: a complete DIDADIT partial file without its index is resumed instead of received
  anew; a read error while sending a text file aborts the transfer; the end of an overlong line
  is never taken as a transfer header.
- Hostmode keeps its short waits (they took 100 ms each); a link device that fails while
  starting closes its port with an error; restored Pactor links keep their flag.
- Settings: `.reg` files written by Wine are read correctly; a settings file reached through a
  symbolic link stays linked when saved.

## Paxon NT 4.0.4009 (Build 4009, 2026-12-11)

- Linux (X11): fixed the display scaling broken since 4.0.4006. The scale reported by the
  desktop's font DPI (`Xft.dpi`) is rounded to the nearest quarter (e.g. 101 dpi → 100 %,
  120 dpi → 125 %), one guessed from the monitor size to a whole factor, as before 4.0.4006.
  Text and icons are sharp again and windows have their usual size. Windows, macOS and Wayland
  are unchanged.

## Paxon NT 4.0.4008 (Build 4008, 2026-12-11)

- New: 32-bit x86 Linux (i686), as `.deb` for Debian i386 (e.g. Debian 12) and as `.tar.gz`.
- Fixed for 32-bit systems: placeholder widths and file lengths no longer depend on the word
  size.

## Paxon NT 4.0.4007 (Build 4007, 2026-12-10)

- A new language (Tools › Language) takes effect at once, without a restart; open windows are
  switched in place.
- KISS and 6PACK: a serial port that disappears (USB adapter unplugged) is opened again every
  5 seconds, as for hostmode.
- Window positions are stored with their display scale and come back to the same place on
  monitors with different scaling.
- Aligned with Delphi Paxon 3.10: one error sound for a refused AutoBIN header (`#NO#`),
  received PGP keys imported with `import-clean,import-minimal`, a text file with a BOM that is
  not UTF-8 is sent as it is without the BOM.

## Paxon NT 4.0.4006 (Build 4006, 2026-12-10)

- Windows: dialogs have their title bar again (missing in 4.0.4005).
- Display scaling of 125 %, 150 % and 175 % is drawn natively and sharp instead of stretched.
- Linux arm64 packages (e.g. Raspberry Pi OS 64-bit): deb, rpm, Arch, AppImage and tar.gz.
- File transfers:
  - DIDADIT accepts data only up to 64 blocks beyond what has arrived; partial files in
    `Incomplete Files` expire after 30 days and may use at most 8 GiB or half the free space.
  - New setting "Automatic reception": always, not from mailboxes and digipeaters, or never.
  - Text files in UTF-8 are sent as Windows-1252, as are the notices Paxon sends itself.
  - AutoBIN plays the error sound after a CRC error.
- PGP: keys of other stations go into Paxon's own key ring (`Station Keys` in the data folder),
  not into your personal one.
- AX.25: frames with invalid callsigns are only shown in the monitor; a disconnect requested
  after the data survives a link reset; SSIDs only `-0` to `-15` (old forms are converted);
  receive flow control as in Delphi Paxon (RNR when the program falls behind).
- A hostmode TNC whose serial port disappears (USB adapter unplugged) is opened again every
  5 seconds.
- Only one Paxon runs per settings file (`paxon.lock`); a second start brings the first to the
  front.
- Window positions, history and held connections are kept in `state.toml` next to
  `paxon.toml`, so the settings file only changes when settings change.
- Colour dialog translated; access keys, colons and texts that did not fit aligned in English
  and French; dates and numbers on Linux and macOS follow the locale.

## Paxon NT 4.0.4005 (Build 4005, 2026-12-10)

- New window layer (winit 0.31): input methods, file drops on Linux and macOS.
- Faster drawing: menu layouts are cached, console lines are painted in runs, the station
  database is saved without blocking the program.
- Internal restructuring from the review (core, devices, transfers, forms) without visible
  changes.
- Fixed: two controls of the settings dialog had the same name.
- The README is also available in German.

## Paxon NT 4.0.4004 (Build 4004, 2026-12-09)

- Fixes and hardening from a full code review: the AX.25 layer, the file transfers and the
  remote commands are more robust against faulty or hostile input from the other station.
- The settings file `paxon.toml` carries a format version; a damaged file is set aside and
  reported instead of being overwritten, a file of a newer version is never overwritten.
- Takes over the changes of Delphi Paxon 3.9 (build 3035).
- Dialogs no longer stay on top of other programs; on macOS the dialogs of the settings open in
  front of them.
- Sound output no longer reports buffer under- and overruns (macOS).

## Paxon NT 4.0.4003 (Build 4003, 2026-12-09)

- The splash screen and the about dialog show the version.
- macOS: no endless loop while the splash screen is shown.
- Release files are named with the three-part version (`Paxon-4.0.4003-...`).
- macOS: Homebrew installs Paxon NT (`brew install --cask udvlp/tap/paxon`).

## Paxon NT 4.0.4002 (Build 4002, 2026-12-09)

- The first release of Paxon NT: Paxon rewritten in Rust, with Paxon's look as on
  Windows 11, its features, settings and files, for Windows, macOS and Linux.
- Windows: installer and zip; shortcuts and the uninstall entry are named "Paxon NT".
- macOS: a disk image. Linux: deb, rpm (Fedora and openSUSE), Arch package, AppImage,
  Flatpak, Snap and tar.gz.
