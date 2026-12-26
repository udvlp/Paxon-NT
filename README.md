[Deutsch](README.de.md)

# Paxon NT – Packet Radio Terminal

Paxon NT is a packet radio terminal for Linux, macOS and Windows, written in Rust. It fully
replaces [Paxon 3.20](https://github.com/udvlp/Paxon), its predecessor for Windows, written in
Delphi 7 since 1996. It keeps Paxon's features, settings and files, and on every system it
looks like Paxon on Windows 11. New is PaxNet, a node (digipeater) with FlexNet, NET/ROM and
convers, which also runs on a Raspberry Pi or a server without a desktop
([PAXNET.md](PAXNET.md)).

The [manual](https://paxon.app/en/manual/) leads from the installation to the first connection
and explains every part of the program. What is new in each version is in the
[changelog](CHANGELOG.md).

<img src="resources/screenshots/main-en.png" width="700"
  alt="The main window of Paxon NT: a connection to a node, the input area, the channel bar and the monitor">

* **Version:** 4.0.4057 (continues Paxon 3.20)
* **Platforms:** Windows (x64; Windows 7 SP1 and later as a 32-bit build), macOS (universal),
  Linux (x64, arm64, 32-bit x86 and 32-bit ARM); no administrator rights needed
* **Language:** Rust, own widget layer drawn in software (same pixels on every system)
* **License:** [MIT](LICENSE.md)

The user interface is available in German, English, French, Spanish, Italian, Portuguese and Dutch.

Releases for Windows (x64, and Windows 7 32-bit x86: installer and `.zip`), macOS (universal
`.dmg`) and Linux (x64 and arm64: `.deb`, `.rpm`, Arch package, AppImage and `.tar.gz`; 32-bit
x86 (i686, Debian i386) and 32-bit ARM (armv7, Debian armhf from Debian 13 / Raspberry Pi OS
trixie on): `.deb` and `.tar.gz`) are on the [releases page](https://github.com/udvlp/Paxon-NT/releases). On macOS, Homebrew installs it
from the tap `udvlp/tap`: `brew install --cask udvlp/tap/paxon`.

---

## Features

**Connections**

* Several simultaneous channels with channel switching, monitor and status line
* Station database with callsigns, notes, passwords (user/sysop) and automatic password
  response; the password window opens after the login and after your own commands such as
  `SYS`, `SYSOP`, `PRIV` or `PW`
* Stations heard: while the monitor is the active channel (F12), the area below it lists them with
  the time, the radio channel, the path (direct or through which digipeaters), the number of
  frames and, with the soundmodem, level and quality of the last one; a double click opens the
  connect dialog. Other stations get the last ten with `//mheard`
* The monitor names other protocols (NET/ROM, FlexNet, IP, ...) and shows what NET/ROM and
  FlexNet nodes tell each other as readable lines; File › Record monitor writes the frames of all
  radio channels into a file for Wireshark (pcapng). A filter (Settings › Monitor) shows only the
  frames of certain callsigns (`DB0ABC DG1FAZ-7 DB0*`) or of one radio channel
* The monitor shows APRS frames as one readable line: positions with decimals from `!DAO!`,
  course, altitude, power, antenna and range (PHG, RNG), the status and the radio of Mic-E
  stations, raw sentences of GPS receivers, objects, messages, weather and telemetry (the values
  as sent)
* View › Follow connection (also in the monitor's context menu) reads along a connection of
  others: the text of both stations in order, frames sent again only once, missing ones marked;
  it begins with what was heard before the window opened
* Connection › Beacon sends a text as UI frame, also through digipeaters, once or every 1 to
  1440 minutes, with the time, the version or the first line of a file in it if you like. As
  APRS position it takes a locator or coordinates, a symbol and a comment, and shows what goes
  out. While beacons repeat, their mark is at the right of the menu bar, and Connection › Beacon
  opens their list, where they are switched on and off and changed. After a new start of the
  core only those go on for which you have chosen it
* Other programs (new), such as those for APRS, work over Paxon's devices, on the same computer or
  in the local network: a KISS server over TCP and an AGWPE server, each switched on in the core
  switcher's Reachable from other computers with its port and the radio channels it offers. Their
  frames show in the monitor as Paxon's own do. Over the AGWPE server programs also connect to
  stations and are called, under callsigns of their own, and read the monitor. Neither protocol
  has a password; the servers can be opened for some addresses of the network only. Over hostmode
  TNCs and FlexNet, connections and UI frames with text work, other frames of a program do not go
  out
* A greeting of its own for the time when no window (and no Paxon Remote) is connected to the
  core: Settings › Texts, "Connect text (away)", also per station. Left empty, the usual connect
  text is sent
* Compression of the text on a connection, as TNT and LinPac have it: `//COMP ON` asks the other
  station to pack every frame from then on, `//COMP OFF` ends it; for text about a third less to
  send
* Remote commands: control your own station over the radio link; `//del` only after a sysop
  login with `//sys` (MD5 over a random number and the sysop password from the station
  database). `//time` answers with date and time, `//uptime` with how long Paxon has been
  running, `//activity` with how long ago you last sent something (off until you allow it)
* Several own callsigns with SSIDs; a connect takes an SSID no other connection uses first
* Umlauts in Latin-1 (Windows-1252) and UTF-8: received text is read character by character,
  UTF-8 where the bytes form a UTF-8 character, else Windows-1252. Connection › Character set
  fixes what a connection sends: Latin-1 (Windows-1252, the default), UTF-8 or Automatic (UTF-8
  once the other station has written UTF-8); received text is recognised in any case

**File transfer**

* Send: AutoBIN, DIDADIT, YAPP, 7Plus, GoText, text. The send dialog tells how long the files
  take, from the rate of the last transfer on the connection, else from that of the radio channel
  where Paxon knows it (soundmodem, AATiS modems)
* Pictures are made smaller before they are sent, with a preview, their size and the time they
  take; a picture on the clipboard can be sent, too. The original stays as it is. Files go as ZIP
  if you like, where that makes them smaller
* Receive: AutoBIN, DIDADIT, YAPP, 7Plus, GoText; received files go to the Downloads folder,
  those of a service without one to `received` in its data folder
* YAPP with checksums (YappC) and resuming, for mailboxes and programs without DIDADIT: a file
  that was cut off goes on where it stopped, if the other station can do that
* 7Plus is decoded as soon as all parts are there, lines with one wrong character are
  repaired, and the parts are deleted afterwards; for missing or damaged lines an `.err` file
  is written for the sender, and his correction file (`.cor`) completes the file once it is
  received, as with 7PLUS 2.25 (`decode_7plus` and `delete_7plus_parts` in `[files]` of
  `paxon.toml`)
* When an `.err` file comes back for a file sent with 7Plus, Paxon writes the correction file and
  asks whether to send it. It finds the file where it was sent from; one changed since gets none
* Send queue, templates, splitting of large files (BinSplit), pre- and post-processing,
  CRC and MD5 checks
* Send files by drag and drop onto the console, a channel button or the send dialog

**PGP**

* Clear-signing of outgoing text with GnuPG (`gpg`); the passphrase is asked by GnuPG's own
  pinentry window
* Verification of incoming signed messages, optional import of received public key blocks
  (off by default) into a key ring of Paxon NT's own (`Station Keys` beside the settings), not
  the personal one; blocks containing secret keys are refused

**TNC or modem connection**

* **FlexNet** via `flxapi32.dll` (Windows only, through the 32-bit helper `paxon-flexnet.exe`)
* **Hostmode** over a serial port: TNCs with TheFirmware (TF) and other WA8DED-compatible TNCs;
  on macOS and Linux the port is chosen by name (USB adapters)
* **AXUDP**: AX.25 over UDP to a node or another station, without a TNC. Paxon NT handles AX.25
  layer 2 itself, with the scope and timing of TheFirmware 2.7b, plus AX.25 2.2 (modulo 128, XID,
  SREJ received): 2.2 is accepted from stations that offer it; own connects use SABM. The line
  `@V 2` in the port's parameters makes a port try SABME first, with SABM as the fallback, `@V 0`
  keeps it at 2.0 only. As in Paxon, datagrams are taken from the remote station's IP address
  only (any source port), without further authentication. Devices with the same local UDP port
  share it, so that a node can have many partners on one port. Datagrams of AXUDP version 2,
  whose header tells the level and quality of a frame at a remote receiver, are read as well;
  the list of stations heard shows them.
* **AXIP**: AX.25 straight in IP packets (protocol 93, RFC 1226), without UDP, for nodes that
  still speak it. Layer 2 runs as with AXUDP. There are no ports: a device is known by the
  address of its remote station (IPv4), so each station can have one device only, and routers
  with NAT mostly do not pass the protocol. It needs rights that Paxon NT does not have by
  default, see [Runtime requirements](#runtime-requirements); where both are possible, AXUDP is
  the simpler choice.
* **KISS** and **6PACK** over a serial port: TNCs that only do HDLC and key the transmitter.
  Layer 2 runs as with AXUDP; with 6PACK Paxon NT also does the channel access (p-persistence
  with the TNC's DCD). 6PACK works as the FlexNet driver `6pack.dll`: a device serves one TNC
  of a ring of up to seven on the port (its number where KISS has its port), and "Calibrate" on
  the device page calibrates it for a minute, or until "Stop". For several TNCs of a ring, such
  as the two modems of a TNC3S, or several ports of a multi-port KISS TNC, add one device each
  on the same serial port with its own number; they share the port (with the baud rate and
  handshake of the device that opened it first) and each is a port of its own when connecting.
  A KISS TNC that knows a checksum on the serial line (SMACK, or that of RMNC and FlexNet) can
  use it: a frame that the line damages is then dropped and sent again. The page KISS mode of
  its settings switches a TNC into KISS with lines for its command mode, again when it falls
  back into it, and out of KISS when the device closes; templates fill in the lines for a TNC2
  (TAPR or TheFirmware) and for the TNCs in the Kenwood TH-D72, TM-D710, TH-D74 and TH-D75 with
  data band and 1200 or 9600 bit/s (untested with the radios so far)
* **SRP** (new: not yet tried with a real TNC), the Serial Ring Protocol of DL1GJI, whose
  master (X)NET calls SRPM: several TNCs in a ring on one serial port, up to 16 radio ports,
  each frame with a checksum. It runs on a TNC2 and a TNC3 with the software TRKISS. The TNCs
  number their ports themselves, in the order in which they follow each other in the ring; add
  one device per port with its number (from 0), all on the same serial port. Layer 2 runs in
  Paxon NT, the TNCs do the channel access. The status names the TNC's version and the baud
  rate of its modem once the TNC reports them, and says when the ring does not answer or has no
  such port; "Calibrate" on the device page calibrates. A TNC that has to be switched on first,
  such as the SCS PTC-IIpro and DR-7800 (command `@K`), gets lines for its command mode while
  the ring does not answer: the page KISS mode of the settings, as with KISS, for one port of
  the ring; leaving KISS at the end is up to the device that closes last. A core on another
  computer needs a version that knows the device as well, and an older window does not show it.
* **IPKISS** (new: not yet tried with a real TNC): a TNC4e of DL1GJI's on the network, which has an
  IP address for each of its radio ports; add one device per port with its address. Frames go as
  AXUDP (UDP port 93) or AXIP, as `ipkiss` was started on the TNC, which must name this computer
  as its destination. Layer 2 runs in Paxon NT, the TNC does the channel access and gets TXDELAY,
  persistence, slot time, TXTAIL and duplex, again every minute and after a reset. The status names
  its version and the baud rate of its modem once the TNC reports them. It cannot say that a TNC
  does not answer, since a TNC may keep silent. For a TNC without checksums (`ipkiss -c`) switch off
  the check of them. A core on another computer needs a version that knows the device as well, and
  an older window does not show it.
* **AATiS modems** AS296 and AS607 on the USB (9600 and 4800 baud FSK, 1200 baud AFSK, and
  the two satellite modes 9600/1200 and 1200/9600), without a driver: Paxon NT talks to them as
  USB HID devices, sets mode and TXDELAY, and does layer 2 and the channel access
  (p-persistence with the modem's DCD) itself; the frames carry the FlexNet CRC, as DG1CPA's
  Linux driver sends them. Linux needs the udev rule `packaging/linux/70-paxon-aatis.rules`
  for `/dev/hidraw*`; the .deb, .rpm and Arch packages install it, the tar.gz carries it
  (copy it to `/etc/udev/rules.d` and plug the modem in again).
* **PR430** over a serial port: the 70 cm transceiver with its 6PACK modem, as the FlexNet
  driver `pr430.dll` drives it. Paxon NT sets frequency, shift, mode (9600 baud FSK, 1200 baud
  AFSK) and transmit power from the device settings and shows the transceiver's frequency and
  mode in the status; "Calibrate" on the device page calibrates it. The Quansheng UV-K5 V3 with
  its 6PACK firmware is driven the same way, on 2 m too.
* **Direwolf**, the software TNC (sound card modem), over TCP with KISS: computer and KISS TCP
  port (default `localhost:8001`), the KISS port is Direwolf's radio channel. Layer 2 runs in
  Paxon NT as with KISS; Direwolf keys the transmitter and does the channel access with the
  timing of its configuration file, unless "Send parameters to TNC" is set. The status shows
  Direwolf's version (1.7 and later); while Direwolf does not run, Paxon NT tries to connect
  every 5 seconds. If asked to, Paxon NT starts Direwolf on this computer when it does not run
  (the program, by default `direwolf` on the PATH, and its configuration file, passed with
  `-c`), at most once a minute, on Windows in a console window of its own; Direwolf keeps
  running when Paxon NT ends. Other programs that offer KISS over TCP work the same way.
* **AGWPE** (new: not yet tried with a real server): the AGW Packet Engine, or another program
  with its TCP interface: computer and TCP port (default `localhost:8000`), the radio port of
  the server as it counts them (from 1), and user and password for a server that asks for a
  login (the interface sends them unencrypted). Only raw frames go through it: layer 2 runs in
  Paxon NT as with KISS, not in the server, which keys the transmitter and does the channel
  access with its own timing. While the server does not run or does not answer, Paxon NT tries
  to connect every 5 seconds; the status says why. A core on another computer needs a version
  that knows the device as well, and an older window does not show it.
* **PaxNet** (new), a node (digipeater) in the core, set up with
  Tools › PaxNet, with a callsign of its own. Stations connect to it or through it, also from one
  radio channel to another (AXUDP, AXIP, KISS, 6PACK, SRP, IPKISS, AGWPE, Direwolf, soundmodem and the like, not
  hostmode and FlexNet); at its prompt they connect onwards and ask for the stations heard, the
  users and your texts. Beacons under its callsign (Connection › Beacon) and a list of blocked
  stations belong to it. With other nodes it
  speaks FlexNet (link times, destinations, search for the way, header compression) and NET/ROM
  (NODES broadcasts, INP3), so that stations reach far destinations by their callsign alone; it
  runs on the air with links to FlexNet and (X)NET, and was tried with (X)NET 1.39, LinBPQ and
  FlexNet32 over AXUDP. It can be DAMA master on a port,
  ports on one transmitter take turns, and a sysop may log in from outside with a password that
  never goes over the air. One of its SSIDs can be a station on a port, a BBS for example (neighbour
  `2 DB0XYZ-8 LOCAL`): others know the node only, a connect to DB0XYZ-8 reaches the BBS from
  everywhere, and the node itself while the BBS does not answer. It has a convers, a conference
  in channels with the protocol of ppconvers: `CONVERS [channel]` at the prompt leads into it, `/help`
  lists its commands, and partners entered in the settings (over radio or over TCP on the
  Internet, each names the other one) join it with those of other nodes; tried with conversd-saupp
  1.70a and (X)NET 1.39. A sysop may also enter them in the convers itself (`/links DB0XYZ`,
  `/links - DB0XYZ`). At the prompt the sysop sees all settings of PaxNet but the password and
  changes them over the air, with the commands of FlexNet (`MY`, `L`, `P`, `MODE`, `WRITE`; `H` lists
  them): what could shut the sysop out goes back after 10 minutes unless it is kept with `OK` over a
  new connection. After the login everything on that connection counts as the sysop's, as with
  FlexNet: somebody who sends under the same callsign could slip in commands. Each port has
  a number of its own, for PaxNet and the monitor alike, and a channel can be for PaxNet only, not for Paxon. It is off until you switch it on there; while it
  runs, Paxon goes on without a window. A short restart, for an update say, does not end its
  connections: visitors, neighbours and the convers go on after it (partners over TCP are called
  again). You visit it yourself through the channel "PaxNet" of the
  connect dialog; View › PaxNet Status lists its neighbours, destinations and connections. One per core; a
  core on another computer needs a version that has it as well. On a Raspberry Pi or a server without
  a desktop it needs the core only: [PAXNET.md](PAXNET.md) leads from the package to the running node.
* **Soundmodem** (new): the sound card as the modem, with no other
  program, on every system: 300 baud AFSK (1600/1800 Hz), 1200 baud AFSK (1200/2200 Hz) and
  9600 baud FSK after G3RUH (needs a sound card of at least 38400 Hz and a radio with a 9600
  baud port). Recording and playing device (default: the system's), transmit level, and the
  PTT: none (VOX), RTS or DTR of a serial port, a GPIO pin of a USB sound chip of the CM108
  family (most sound card interfaces; Linux needs read and write access to its
  `/dev/hidraw*`), or CI-V, the command interface of Icom transceivers (an IC-705 then needs
  its USB cable only; its address and baud rate as set in the transceiver, not yet tried with
  a real one). Several soundmodems can use one sound card: two transceivers on its left and
  right channel, each with its own PTT (RTS and DTR of one serial port, for example), or 1200
  and 9600 baud at the same time on one transceiver. For that, choose the same devices,
  channels and PTT for both; they then wait for each other, and while one sends the other does
  neither send nor listen. The demodulator decodes with several slicers at once and so copes with
  the tilt of the audio between radios; layer 2 and the channel access (p-persistence with
  the demodulator's DCD) run in Paxon NT as with the AATiS modems. Forward error correction:
  frames go as plain AX.25, as FX.25 (Reed-Solomon check bytes that AX.25 receivers skip) or
  as IL2P (with or without its CRC; only IL2P stations read it); received, all of them are
  understood at once. The page Reception of its settings shows the level of the recording
  while the device runs (too low, good, overdriven), whether the channel is busy, the frames
  received, corrected and damaged, and level and quality of the last one; the device list
  shows them in short. To set the deviation of the transmitter, "Calibrate" on the device
  page sends a test signal for a minute, or until "Stop": mark, space or alternating tones, at 9600 baud a bit
  error test, whose errors the page Reception of another station with Paxon NT counts. Beacons and
  other UI frames that have waited for a free channel for a minute are no longer sent. Written for Paxon NT from the published descriptions and
  specifications (MIT); no code of Dire Wolf or its ports.

**User interface**

* German, English, French, Spanish, Italian, Portuguese and Dutch
* Configurable sounds, colors and fonts; terminal font included
* Notifications of the system (new) while Paxon is not in front: a station connects or rings;
  if you like also received text, disconnects and file transfers, each switched on beside its
  sound in Settings › Sounds. A click brings up the channel. (Linux: the desktop's notification
  service; macOS asks once whether Paxon may show them.)
* The system's window frame; at the right end of the menu bar the core switcher (the core the
  window works with, by name: this computer's or one on another computer, connected or lost; a
  click opens the list of cores) and the devices' symbol (all ready or not; a click opens
  Settings › Devices)
* New versions: offered when they appear, and installed with one click (see below)

## New versions and privacy

Paxon NT sends nothing anywhere except over your radio ports, with one exception that you
choose: the check for new versions.

* **When:** at its first start Paxon NT asks whether it may look for new versions. Only if you
  agree does it ask GitHub, at every start and then every hour. You can change your answer in
  Settings › Advanced. Info › Check for Updates asks once, whenever you click it.
* **What is sent:** a request to `api.github.com` for the latest release of Paxon NT. Like any
  connection it shows GitHub your IP address and the time; the request names only Paxon NT and
  its version (`User-Agent: Paxon-NT/<version>`). Paxon NT keeps the newest version offered in
  `client.state.toml`, so that it offers each version once.
* **Installing:** a new version is downloaded only when you agree. Installed by the Windows
  installer, as the macOS app or as an AppImage, Paxon NT downloads the release's package and
  `SHA256SUMS.txt` from that GitHub release, installs the package only if its checksum matches
  (on Windows also only if Windows trusts the installer's signature and it is by the publisher
  of the installed program), quits and starts the new version (on Windows after Windows has
  asked for administrator rights). An AppImage named as the release names it
  (`Paxon-<version>-x86_64.AppImage`) is replaced by the new one under its new name; one you
  renamed keeps your name. The update replaces the window and the core together.
* **Linux packages (.deb, .rpm, Arch):** after your Yes the system asks for the password
  (`pkexec`), and the installed core program, as root, downloads the packages of `paxon-core`
  and `paxon` from that release, checks them against `SHA256SUMS.txt` and installs them with
  the system's package manager; the window passes it nothing but the version. Then Paxon NT
  asks before it closes and starts the new version. A core running as a service, of the system
  or of the user, is restarted; a core of the window is replaced by the new one, its
  connections kept as at every end. Where the system cannot ask for the password (no `pkexec`,
  no polkit agent in the session), Paxon NT offers the release page.
* **Other packages (zip, tar.gz)** are updated as they were installed; there Paxon NT opens the
  release page.

---

## Runtime requirements

* Windows 10/11 (x64), Windows 7 SP1 or later (32-bit build), macOS, or Linux with X11 or
  Wayland
* Linux: ALSA for sound; file dialogs through xdg-desktop-portal or zenity; `pkexec` (polkit) to
  install new versions of the .deb, .rpm and Arch packages from the window
* Depending on the configured device: FlexNet (`flxapi32.dll`, Windows), a serial TNC in
  hostmode, KISS, 6PACK or SRP, an AATiS USB modem, a PR430, Direwolf, an AGWPE server, an
  AXUDP or AXIP remote station, a TNC4e with IPKISS, or a sound card with a radio interface
* For AXIP (and IPKISS over it) the right to open raw sockets. Without it the device says so in its status, and
  everything else runs on:
  * Windows: administrator rights, so start Paxon NT with "Run as administrator" (the service
    runs as LocalService and cannot use AXIP). The firewall must let the packets in, for example
    `netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=<remote station>`.
  * Linux: the capability `CAP_NET_RAW`. The system service gets it with
    `sudo systemctl edit paxon-core.service` and the lines `[Service]`,
    `CapabilityBoundingSet=CAP_NET_RAW` and `AmbientCapabilities=CAP_NET_RAW`, then
    `sudo systemctl restart paxon-core.service`. For a core that runs as the user:
    `sudo setcap cap_net_raw+ep /usr/bin/paxon-core` (for every user of the computer, and to
    be repeated after each update).
  * macOS: root rights only, which neither the app nor its services have.
* For a local UDP port below 1024 on Linux, such as port 93 of IPKISS over AXUDP, the capability
  `CAP_NET_BIND_SERVICE`, given in the same way as `CAP_NET_RAW` above.
* For PGP: GnuPG 2 (on Windows e.g. from [Gpg4win](https://www.gpg4win.org/)). Paxon NT looks
  for `gpg` in `Program Files\GnuPG\bin` and on the path.

FlexNet and GnuPG are separate programs by their respective authors. They are not part of this
repository.

**Settings** are stored in a file `paxon.toml` in the user's configuration folder
(`%APPDATA%\Paxon`, `~/Library/Application Support/Paxon`, `~/.config/paxon`), not in the
registry. At the first start on Windows, Paxon NT takes over the settings of an installed
Delphi version from `HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon`. `paxon.toml` holds the
settings of the core (callsigns, devices, channels, texts, folders); those of the window (look,
sounds, notifications, splash screen, update check) are in `client.toml` next to it. What the program keeps
for itself while it runs is in `state.toml` (the connections kept over a restart; those of PaxNet are in
`paxon-paxnet.state` from the end to the next start) and
`client.state.toml` (window positions, the lists of last used entries). The first save of a
`paxon.toml` of an earlier version moves the window's values to the new files and keeps the
old file as `paxon.toml.bak`. Another settings file (`--config test.toml`) has its own
`test.state.toml`, `test.client.toml` and `test.client.state.toml`. Command line:

```
paxon [--config <paxon.toml>] [--lang DE|EN|FR|ES|IT|PT|NL] [--import-registry | --import-reg <file.reg>]
paxon --version
```

`--import-registry` imports the Delphi settings again, `--import-reg` from a `.reg` export (for
example to move them from Windows to another system); the old file is kept as `paxon.toml.bak`.

Paxon NT installs next to the Delphi version: both can be installed at the same time.

Started as an AppImage, Paxon NT adds its menu entry and icon for the user
(`~/.local/share/applications/paxon.desktop`, `~/.local/share/icons/hicolor`), so that desktops
such as GNOME show its icon; the entry follows the AppImage when it is moved. It writes nothing
where a package has installed Paxon or where a `paxon.desktop` of the user's own is there.

The window is drawn at the display's scale (Windows, macOS, Wayland). X11 has none: there
Paxon NT takes the font resolution `Xft.dpi` that the desktop sets (120 is 125 %, 192 is
200 %), as GTK and Qt programs do, and 100 % without it. `WINIT_X11_SCALE_FACTOR` sets the
factor directly (`2`), or `randr` takes it from the monitor's size. The log `paxon.log` names
the scale and where it came from.

### Backup, moving, diagnosis

File › Backup puts the settings, the station database, your own sounds, the stations' PGP keys
and, if you like, the texts of the channels into one ZIP file. Passwords and keys go in only
encrypted with a password you choose (AES-256-GCM, the key from the password with PBKDF2),
otherwise they are left out. Restore first shows what a backup contains and asks what of it to
take. Paxon then ends, starts again and puts it in place; what was there before is kept in the
folder `Backups` next to the settings, with its passwords, and can be restored the same way.
The access keys of other computers and the key for the relay are a choice of their own: take
them only when the computer replaces the old one, as two cores with the same key disturb each
other at the relay.

The diagnosis package holds the logs, the versions, the names and sizes of Paxon's files and
the settings without passwords and keys; callsigns and addresses are in it.

Without a window, and for a service (its settings file with `--config`, the core stopped for
`--restore`; the password is read from the console):

```
paxon-core [--config <paxon.toml>] --backup <file.zip> [--with-texts] [--with-keys]
paxon-core [--config <paxon.toml>] --restore <file.zip> [--with-keys]
paxon-core [--config <paxon.toml>] --diagnosis <file.zip>
```

### Window and core

Every package carries two programs: the window `paxon` and the core `paxon-core` (ports,
connections, transfers; no windows). The window starts the core beside it and talks to it over
a WebSocket on this computer; it does not run without `paxon-core`. The core can also run on its own as
a service, so that the connections go on without a window and windows on other computers
connect to it (core switcher › Reachable from other computers):

```
paxon-core --install-service [--system|--user] [--config <paxon.toml>] [--listen <address>]
paxon-core --uninstall-service | --service-status [--system|--user]
paxon-core --check [--system|--config <paxon.toml>]
paxon-core --status [--json] | --node <call> [--system|--config <paxon.toml>]
paxon-core --list-devices
paxon-core --setup-paxnet | --edit [--user|--config <paxon.toml>]
sudo paxon-core --install-update <version>|latest
```

`--status` shows how the core that runs does: its ports, and PaxNet with its neighbours,
destinations and visitors (`--json` for programs; exit code 1 if something does not work, 2 if no
core runs). `--node` opens the prompt of PaxNet in the terminal, connected as `<call>` with the
rights of its sysop. Both take the user's core or, if none runs, that of the system service, and
start none. `--list-devices` prints the serial ports, AATiS modems and sound cards as the settings
name them.

`--setup-paxnet` sets PaxNet up by questions in the terminal (in German or English), with its service.
`--edit` opens a copy of the settings in an editor and takes it only once it has been looked over as
`--check` does. Both are about the system service's settings (on macOS the user's) unless `--user` or
`--config` names others, and start the service anew with them. `--install-update` installs a release
over the Linux packages; `latest` asks GitHub for the newest one. The packages have a man page,
`man paxon-core`.

`--check` looks the settings over without starting or changing anything: mistyped keys, lines of
PaxNet that cannot be read, ports that do not exist, and the ports with their numbers and names
(exit code 0 without problems, else 1). `--system` with it, and with `--add-client`,
`--remove-client`, `--clients`, `--relay`, `--backup`, `--restore` and `--diagnosis`, means the
settings of the system service. `--help` lists all options. The log names the ports, how they do,
PaxNet with its neighbours, and what is wrong with the settings. A service whose settings file
cannot be read ends and leaves the file as it is (a core of the user sets it aside and starts with
the defaults).

* **Windows:** the setup offers "Set up Paxon Core as a service" (silent: `/SERVICE`): the
  service `PaxonCore` under LocalService with its data in `%ProgramData%\Paxon NT`, and an
  inbound firewall rule "Paxon NT Core" for `paxon-core.exe` on private and domain networks.
  `--user` sets up a task at logon instead.
* **Linux:** the .deb, .rpm and Arch packages come in two: `paxon-core` (the core, its systemd
  units for the system and the user, the account `paxon` with `/var/lib/paxon`, the udev rule;
  it needs only glibc, libgcc and libasound, so it installs on a Raspberry Pi without a
  desktop) and `paxon`, which needs `paxon-core` of exactly its version (the .deb: of its
  version or a newer one). Install and update both in one command. The packages never
  switch the service on; an update restarts a running one, removing the package stops it. The
  tar.gz has both programs; the AppImage runs the core with `--core`
  (`./Paxon-<version>-x86_64.AppImage --core --install-service --user`). Other init systems run
  `paxon-core --service --config <file>`; `packaging/linux/paxon-core.openrc` is an example for
  OpenRC.
* **macOS:** `Paxon.app/Contents/MacOS/paxon-core`; `--install-service` sets it up as the
  user's LaunchAgent `app.paxon.core`.

The window does the same in the core switcher's Reachable from other computers › Running
without a window, one choice of four: Paxon runs only while a window is open, on after the
window until the logout, from the user's login (the user's service) or from the computer's
start (the computer's service: administrator rights, which the system asks for; the service
takes over the data of the window's settings with `--take-data <paxon.toml>`). The page shows
how Paxon runs now and what the choice means; OK or Apply sets up the service chosen and
removes the one before. Its own core ends first, and the window goes over to the service's
core.

A window with the default settings takes the running core of the system service instead of
starting one of its own, where it may read the service's key: on Windows the user who set up
the service, on Linux and macOS the members of the group `paxon` (`_paxon` on macOS; the user
who set it up with sudo is added). A service logs its start, its end, errors and refused
connections to the system's log as well: the Windows application log (source `PaxonCore`), the
macOS unified log, on Linux the journal.

A window on another computer needs a key of the core. On the core's computer, the core
switcher's Reachable from other computers chooses this computer only or the local network (all
its networks, port 7040; another address or port under More; it applies at once and shows the
address others reach the core at) and allows the other computers one by one: Allow a computer
gives the new one's key as an access line `paxon://connect?...` and its QR code, to copy or scan
(without a window, `paxon-core --add-client <name> --qr`); the list shows when each connected
last, and Block takes a computer's key back (a key's name counts in any case). On the other
computer, the core switcher's Add another computer takes the access line from the clipboard or
pasted in (or the address, the key's name and the key under By hand) and a short name (empty:
the other computer's name); OK tries the connection first: reached, the core goes into the
switcher's list (`<stem>-cores.toml`, kept in order, renamed and given a new access with
Manage) and the window goes over to it at once, and back to the local one from the list; not
reached, the dialog says why and can add it all the same. What is written ahead in the input
lines stays with the core it was written for. A core behind NAT is
reached through a relay when its user turns that on (Reachable from other computers, preset to the public
relay `wss://relay.paxon.app`, or `paxon-core --relay <wss://...>`): the address is tried first,
then the relay. Files to send go to the core's computer first; File › Files on <name> fetches what
the core received, and the folders of the settings are chosen on the core's computer. A core
older than the window is offered an update to the window's version (also in the core switcher's list):
the core of the Linux packages and the Windows service install it through a helper with
administrator rights (`paxon-core-update.path`, the service `PaxonCoreUpdate`), which takes
only the version from the core and downloads and checks the release itself; an AppImage or the
macOS app replace themselves. Without a service, a window on the core's computer updates itself
and its core after a notice; with no window there, the core starts the new version itself.

Without a window on its computer, a core is made reachable in its settings file: `listen` in
`[general]` of `paxon.toml` (`/var/lib/paxon/paxon.toml` for the Linux system service,
`%ProgramData%\Paxon NT\paxon.toml` for the Windows service, `/Library/Application
Support/Paxon NT/paxon.toml` for the macOS one, else the user's file named above). It is the
address and port others reach the core at: `"0.0.0.0:7040"` on all the computer's networks, an
address of its own (`"192.168.1.20:7040"`) on that network only, 7040 when the port is left
out, and only this computer when it is empty or missing. The core follows a change while it
runs. `--listen <address>` instead fixes the address for that run, and the setting is not read
(`--install-service --listen` writes it into the service's command line). Each other computer
is then allowed with `paxon-core --add-client <name> --qr`, for the system service with its
settings: `sudo paxon-core --system --add-client <name> --qr` (the
keys the service reads are in the file next to its settings; what root writes there stays the
service account's). On Linux the port must be open in the firewall; on Windows the setup's
firewall rule lets the core through on private and domain networks.

```toml
[general]
listen = "0.0.0.0:7040"
```

The servers for other programs are switched on there too (each key may be left out; these are the
defaults, but for `on`), and `paxon-core --status` tells how they stand:

```toml
[programs.kiss]
on = true
port = 8001      # AGWPE, [programs.agwpe]: 8000
network = false  # true: programs on other computers too (there is no password)
allowed = []     # of them only these, such as ["192.168.1.20", "192.168.2.0/24"]; []: all
radio = ""       # one port, by its name as paxon-core --check prints it; "": all
sent = false     # true: the programs also get what Paxon and other programs send
```

### Relay (self-hosting)

`paxon-relay` lets a window reach a core behind NAT: both connect outward to the relay, which
passes their end-to-end encrypted bytes through and keeps nothing. It has its own version and
releases (tags `relay-v<version>`), each with `paxon-relay-<version>-linux-x86_64.tar.gz` and
`paxon-relay-<version>-linux-aarch64.tar.gz`: the program, its systemd unit and `relay.toml`;
[packaging/relay/README.md](packaging/relay/README.md) describes the installation behind a
reverse proxy with TLS: the relay itself speaks plain WebSockets on loopback, the proxy adds TLS
(`wss://`). The relay is not part of the program's packages.

---

## Layout

| Crate | Content |
|---|---|
| `crates/paxon` | The window `paxon`: windows, dialogs (`src/forms`, one module per form) and their logic |
| `crates/paxon-core` | The core `paxon-core`: the server for windows and apps, its relay link, notifications, the command line |
| `crates/paxon-engine` | The core in a process: devices, extensions (transfers, remote commands, PGP), its settings |
| `crates/paxon-link` | Between window and core: connections, the local core found or started, keys, access lines, the way through a relay |
| `crates/paxon-system` | Services, the end of the session, updates with administrator rights |
| `crates/paxon-backup` | Backup, restore and the diagnosis package, ZIP files |
| `crates/paxon-base` | Version, log, file names, the starters of the shared library |
| `crates/paxon-shared` | `paxon_nt.dll` / `libpaxon_nt.dylib` of the Windows and macOS packages: window and core once, loaded by small starters |
| `crates/paxon-dev` | Developer tool (renders of the forms, self tests); not shipped |
| `crates/proto` | Protocol between core and windows: Noise-encrypted WebSocket messages (also for WebAssembly) |
| `crates/proto-ts` | The TypeScript types of the protocols, generated from the Rust source (for the app Paxon Remote); not shipped |
| `crates/paxon-relay` | The relay server (own version and releases) |
| `crates/widgets` | Own widget layer: framebuffer, drawing, fonts, windows, Windows 11 look |
| `crates/paxcore` | Channels, connections and their text streams, the journal of the consoles |
| `crates/ax25` | AX.25 layer 2 (pure logic, no clock or I/O) |
| `crates/convers` | The convers of PaxNet: users, channels and the protocol between servers (pure logic, no I/O) |
| `crates/node` | PaxNet, the node: connects through it, its prompt, beacons, FlexNet and NET/ROM (pure logic, no I/O) |
| `crates/devices` | AXUDP, AXIP, KISS, 6PACK, SRP and IPKISS TNCs, AATiS USB modems, PR430, Direwolf, AGWPE, soundmodem, hostmode, FlexNet |
| `crates/soundmodem` | AFSK and G3RUH modulator and demodulator with HDLC, FX.25 and IL2P (pure logic, no I/O) |
| `crates/soundcard` | The sound card for the soundmodem: recording and playing |
| `crates/flexnet-api` | PC/FlexNet kernel interface and the pipe protocol of the helper |
| `crates/flexnet-helper` | `paxon-flexnet`: 32-bit helper that loads `flxapi32.dll` |
| `crates/transfer` | AutoBIN, DIDADIT, YAPP, 7Plus, GoText, text transfer, BinSplit |
| `crates/services` | Remote commands, sounds, notifications, sound card access, PGP |
| `crates/stationdb` | Station database |
| `crates/config` | Settings files and the import of the Delphi settings |
| `crates/cp1252` | Windows-1252 (the Delphi version's files, stations sending Latin-1) |
| `crates/delphi` | Formats of the Delphi version that several crates read or write |
| `crates/paxtypes` | Types that the settings, the station database, the services and the core share |
| `crates/pxtext` | Text as Paxon sends it: control characters, line wrapping, its prompt |
| `crates/locale` | The user's formats of date, time and numbers |
| `crates/tempname` | New files with unique names, temporary files |
| `crates/update` | The check for new versions on GitHub, their download and installation |
| `crates/i18n` | The texts in German, English, French, Spanish, Italian, Portuguese and Dutch (`texts/de.toml`, `en.toml`, `fr.toml`, `es.toml`, `it.toml`, `pt.toml`, `nl.toml`) |

The manual is in `handbook/`: a Markdown file per page in German and English, `toc.json` with their
order and addresses, and the drawings. paxon.app shows it; its pictures of windows are drawn by the
program itself.

The console font `Paxon.fon`, the images and the icons are in `resources/` and built into the
program by `crates/paxon/build.rs`.

A form is a module of `crates/paxon/src/forms` whose `build` lays out the controls with the
texts of a language; the texts are keys of the catalogs (`[form.<module>]`). German is the
original: `de.toml` has every text, the other catalogs only translate them, and what they
miss is shown in German. Texts with arguments have `{}` placeholders (`{0}` for the first
argument, `{:02}` for two digits; `crates/i18n/src/format.rs`).

Dialogs and menus are drawn in Segoe UI 9 (`widgets::font::DIALOG_FONT`): the system's
(Windows), else the built-in Selawik, Microsoft's free font with the metrics of Segoe UI.
Characters Selawik lacks come from Paxon Modern. The tests measure every text in Selawik and,
where the system has it, in Segoe UI. `PAXON_FONTS` names a font directory searched first;
`PAXON_FONTS_ONLY=1` leaves out the system's fonts (CI renders with the built-in ones only).

The product version is set only in the root `Cargo.toml` (`version` of `[workspace.package]`,
MAJOR.MINOR.BUILD, now 4.0.4057); `crates/paxon-base/src/version.rs` and the packaging scripts
(`packaging/version.sh`, `version.ps1`) read it from there. A version bump also changes
`Cargo.lock` (`cargo metadata` or any build without `--locked` writes it).

## Build

```
cargo build
cargo test
cargo run -p paxon-dev -- --render settings --page 0 --out out/settings.png --show
cargo run -p paxon-dev -- --render-all out/all --lang EN
cargo run -p paxon-dev --release -- --handbook out/handbook
```

The developer modes are the separate program `paxon-dev` (`crates/paxon-dev`), which the
packages do not ship; `paxon` itself knows only `--config`, `--lang`, `--import-registry`,
`--import-reg` and `--version`. `--render` draws a form as it appears when opened (for the
settings dialog with the page `--page` filled in), `--show` opens it in a window; the renders
are the visual check of a form. `--handbook` draws the pictures of the manual. Paxon NT, not
the Delphi version, is the measure for its forms. `crates/paxon/tests/texts.rs` checks in every
language that the texts fit their controls and that the access keys are unique, `spacing.rs`
the room between the controls and that they stand on common lines, `handbook.rs` the pages of
the manual (with `--features scenes`). Before a commit: `cargo fmt --all` and `cargo clippy
--workspace --all-targets --locked --features services/audio -- -D warnings` (the CI checks
both).

### FlexNet helper (Windows)

PC/FlexNet's `flxapi32.dll` is a 32-bit DLL, which the 64-bit `paxon.exe` cannot load. Paxon NT
starts the helper `paxon-flexnet.exe` (crate `crates/flexnet-helper`) and forwards the kernel
calls through its stdin/stdout. The DLL creates its shared memory in the `Global\` namespace,
which needs administrator rights; when Paxon NT runs without them, it starts the helper once more
with them (one UAC prompt per start of the device) and talks to it over two named pipes, while
Paxon NT itself keeps running without them. Build it for i686 and put it next to `paxon.exe`:

```
rustup target add i686-pc-windows-msvc
cargo build -p flexnet-helper --target i686-pc-windows-msvc --release
copy target\i686-pc-windows-msvc\release\paxon-flexnet.exe target\debug\
```

In debug builds the environment variable `PAXON_FLEXNET_HELPER` names a helper elsewhere (a
release build always uses the one beside the program). The plain `cargo build` also builds the
helper for the host (64-bit): enough for the tests (`paxon-flexnet --fake` serves an in-memory
kernel), but it cannot load the DLL. Setting `PAXON_FLEXNET_TEST_HELPER` to the i686 helper runs
`cargo test -p flexnet-helper` against it.

## Building packages

Scripts in `packaging/` (one directory per system), output in `out/` (staged files in
`out/stage`). `<version>` and `<release>` are the release version VERSION.BUILD from
the root `Cargo.toml` (4.0.4057); only the Windows programs carry the four-part file
version (4.0.0.4057).

| System | Command | Result |
|---|---|---|
| Windows | `pwsh packaging/windows/build.ps1` | `Paxon-<version>-windows-x64-setup.exe` (NSIS, `paxon.nsi`) and `Paxon-<version>-windows-x64.zip` |
| Windows 7 | `pwsh packaging/windows/win7.ps1` | `Paxon-<version>-windows7-x86-setup.exe` (`paxon.nsi` with `X86`, to `Program Files\Paxon NT`) and `Paxon-<version>-windows7-x86.zip`: built for i686 with YY-Thunks and VC-LTL5 (downloaded at pinned versions), for Windows 7 SP1 and later |
| Linux | `packaging/linux/build.sh [--no-audio] [--no-deb] [--appimage] [--arch] [--rpm] [--target i686-unknown-linux-gnu\|armv7-unknown-linux-gnueabihf]` | `Paxon-<version>-linux-<arch>.tar.gz`, `paxon_<version>_<arch>.deb` and `paxon-core_<version>_<arch>.deb`, optional AppImage, Arch packages `paxon-<release>-1-<arch>.pkg.tar.zst` and `paxon-core-<release>-1-<arch>.pkg.tar.zst` and rpms `paxon-<release>-1.<arch>.rpm` and `paxon-core-<release>-1.<arch>.rpm`; `<arch>` is that of the machine, `x86_64`, `aarch64`, `i686` or `armv7` (`amd64`, `arm64`, `i386` or `armhf` for the .deb); `--target` cross-builds the i686 or armv7 tar.gz and .debs on x86_64 (armv7 with `arm-linux-gnueabihf-gcc`, `packaging/linux/armhf-tools.sh` sets up Ubuntu for it, for the ALSA library with 64-bit `time_t` of Debian 13 on, `third_party/alsa`; i686 and armv7 have no AppImage, Arch package or rpm) |
| Arch Linux (AUR) | `packaging/arch/PKGBUILD` with `makepkg` | builds the release's source as the split package `paxon` and `paxon-core`; `packaging/arch/build.sh` tries it in an Arch container |
| macOS | `packaging/macos/build.sh [--universal] [--dmg]` | `Paxon-<version>-macos-<arch>.zip` with `Paxon.app`, optional `.dmg` |
| Relay | `packaging/relay/build.sh` (Linux) | `paxon-relay-<relay version>-linux-<arch>.tar.gz` with `paxon-relay`, its systemd unit, `relay.toml` and `README.md` |

The scripts build with the profile `dist` (release with fat LTO and one codegen unit, about 1 MB
smaller per program; `target/dist`, `target/<target>/dist`); `--no-build` (Windows `-NoBuild`)
packages what is already there.

**Windows** needs NSIS 3 (`makensis` in PATH or in `Program Files (x86)\NSIS`) and the Rust
target `i686-pc-windows-msvc` for the FlexNet helper. The installer offers German, English,
French, Spanish, Italian, Portuguese and Dutch, the MIT license per language, start-menu folder, desktop icon, file types (`.pxd`,
`.pxf`, `.pxi`, `.pxs` with the document icon), uninstaller with "keep settings" or "uninstall
completely". It installs the 64-bit program to `Program Files\Paxon` with its own uninstall
entry in the 64-bit registry view, so an installed Delphi version (`Program Files (x86)\Paxon`)
stays. Contents: `paxon.exe`, `paxon-core.exe`, `paxon_nt.dll`, `paxon-flexnet.exe`, `README.txt`,
`LICENSE.md`, `IBMPlexMono-LICENSE.txt`, `Selawik-LICENSE.txt`. `paxon.exe` and `paxon-core.exe`
are small starters (features `paxon/shared`, `paxon-core/shared`) of `paxon_nt.dll` (crate
`paxon-shared`), which holds the window and the core once, with the forms, fonts and sounds,
and runs in their process. `7z l out\Paxon-<version>-windows-x64-setup.exe`
lists them. The option to set up the core as a service and its firewall rule are described
under "Window and core". A running window or core ends by itself for the installation, its
settings and links kept (`paxon-core --close-running`); afterwards a core that ran without a
window runs again, and a window with the last page of the setup ("Run Paxon" is ticked then).

**Linux** needs `libasound2-dev` for sound (`--no-audio` builds a silent program), `dpkg-deb`
for the .deb (`dpkg-shlibdeps` from `dpkg-dev` fills in library versions); `cargo build`
downloads nothing. Two packages are made from one build, from the trees in
`out/stage/linux/pkg`: `paxon-core` installs `/usr/bin/paxon-core`, the systemd units
(`packaging/linux/paxon-core.service`, `paxon-core.user.service`), `sysusers.d`, `tmpfiles.d`
and the udev rule, and depends on glibc, libgcc and libasound only; its scripts
(`paxon-core.postinst`, `paxon-core.prerm`) restart a running service on an update and stop it
on removal. `paxon` installs `/usr/bin/paxon`, the `.desktop` file and the hicolor icons, and
depends on `paxon-core` of the same version or a newer one, libasound2 (with sound) and the X11
or Wayland libraries. `--arch` packs the same files with nfpm (`packaging/linux/nfpm.yaml`,
`nfpm-core.yaml`) as Arch packages, with the dependencies of `packaging/arch/PKGBUILD`, and
`--rpm` as rpms for Fedora and openSUSE, which require the libraries by soname. For a new release the PKGBUILD needs the new
`pkgver` and the checksum of the tag archive; `arch-pkgbuild.yml` sets both (see below).

The AppStream metadata (`packaging/linux/app.paxon.Paxon.metainfo.xml`, app ID
`app.paxon.Paxon`) lists the releases; the release workflow checks that its newest `<release>`
is VERSION.BUILD.

**macOS**: bundle ID `app.paxon.Paxon`, icon made with `iconutil`; the window
`Contents/MacOS/paxon` and the core `Contents/MacOS/paxon-core` are starters of
`Contents/Frameworks/libpaxon_nt.dylib`, as on Windows; the core's LaunchAgent `Contents/Library/LaunchAgents/app.paxon.core.plist`. The dmg is made with
[dmgbuild](https://github.com/dmgbuild/dmgbuild) (`python3 -m pip install dmgbuild`, macOS 14 or
later; the release workflow pins it in `packaging/macos/dmgbuild-requirements.txt`): a window with
Paxon and a link to Applications on a background with an arrow (`dmg-settings.py`; the background
is drawn by `dmg-background.py`, which needs Pillow).

**Signing** is prepared, not done without credentials: Windows signs `paxon.exe`,
`paxon-core.exe`, `paxon_nt.dll`, `paxon-flexnet.exe`, the uninstaller and the setup when `SIGN_THUMBPRINT` names a certificate in
`CurrentUser\My` (`packaging/windows/sign.ps1`; `SIGN_TIMESTAMP`, `SIGNTOOL` optional). macOS
signs with `MACOS_SIGN_IDENTITY` and notarizes with the notarytool keychain profile
`MACOS_NOTARY_PROFILE` or an App Store Connect API key (`APPLE_API_KEY_FILE`,
`APPLE_API_KEY_ID`, `APPLE_API_ISSUER`).

## CI and releases

`.github/workflows/ci.yml` checks every push: `cargo fmt --check` (`rustfmt.toml`), `cargo deny
check` (`deny.toml`), Clippy with `-D warnings` and the tests on Windows, Linux (x64, arm64 and
i686, the latter cross-built on x64; armv7 cross-built and checked by Clippy only) and macOS,
that all forms render bit-identically on the five, that the protocol builds for WebAssembly,
and it draws the pictures of the manual, sets the core up as a service (Windows and Linux
system service, macOS LaunchAgent) and talks to it.

`.github/workflows/release.yml` builds the packages with the scripts above: Windows installer
and zip (x64, and Windows 7 x86), macOS universal dmg, Linux tar.gz and AppImage and the .deb,
.rpm and Arch packages of `paxon` and `paxon-core` for x86_64 and aarch64 (each on a runner of
its architecture), tar.gz and the .debs for i686 (cross-built on x64 Ubuntu 22.04) and armv7
(cross-built on x64 Ubuntu 24.04, run under qemu for the checks): 27 files and
`SHA256SUMS.txt`. The relay is released apart by `.github/workflows/relay.yml` (tags
`relay-v<version>`).
`.github/workflows/arch.yml` builds the PKGBUILD from the checkout in an Arch container when the
packaging or the dependencies change. Pushing a tag `vVERSION.BUILD`
(the version in `Cargo.toml`, now `v4.0.4057`) waits for the CI run of the same commit on `main`
(without one it runs the checks itself), signs (Certum
SimplySign on Windows, Developer ID and notarization on macOS) and creates a draft release with
the packages, `SHA256SUMS.txt` (every file listed in it attested with its build provenance,
`gh attestation verify <file> --repo udvlp/Paxon-NT`) and the notes from
`packaging/release-notes.md`, headed by
"What's new" from `packaging/whats-new/VERSION.BUILD.md` (a tag without that file fails). The secrets are
in the environment `release` (see the comments in the workflow); a tag without them fails. Run
by hand, the workflow only builds the packages as artifacts, unsigned (on macOS signed ad hoc)
where the secrets are missing.
`.github/workflows/homebrew.yml` moves the cask `Casks/paxon.rb` in
[udvlp/homebrew-tap](https://github.com/udvlp/homebrew-tap) to each published release (version
and SHA-256 of the dmg), with the token `HOMEBREW_TAP_TOKEN` of the environment `homebrew`.
`.github/workflows/arch-pkgbuild.yml` moves `packaging/arch/PKGBUILD` and `.SRCINFO` on `main`
to each published release (`pkgver`, `pkgrel` 1 and the SHA-256 of the tag archive) and
commits them as "Arch: PKGBUILD for VERSION.BUILD".

---

## License

Paxon NT is licensed under the **MIT License**, see [LICENSE.md](LICENSE.md).

The built-in console font Paxon Modern (the "modern font") is IBM Plex Mono Medium (© 2017 IBM
Corp.) with the alternate g, ß, # and l of its stylistic sets as the usual glyphs, renamed
because the license reserves the name "Plex"; the same file as Delphi Paxon's, made there by
`Tools/MakeModernTtf.py`. It is licensed under the SIL Open Font License 1.1, see
[resources/fonts/IBMPlexMono-LICENSE.txt](resources/fonts/IBMPlexMono-LICENSE.txt); the packages carry it as
`IBMPlexMono-LICENSE.txt`.

The built-in dialog font Selawik (© 2015 Microsoft Corporation, with Reserved Font Name
Selawik), Microsoft's free stand-in for Segoe UI with its metrics, draws dialogs and menus where
the system has no Segoe UI (macOS, Linux). It is licensed under the SIL Open Font License 1.1,
see [resources/fonts/Selawik-LICENSE.txt](resources/fonts/Selawik-LICENSE.txt); the packages
carry it as `Selawik-LICENSE.txt`.

The FlexNet interface follows the C headers of FlexNet (DK7WJ). The AX.25 layer reproduces the
layer 2 behavior of TheFirmware 2.7b (NORD><LINK) without taking over its code.

## Author

Copyright 1996–2026 Ulf Haueisen, DG1FAZ, <ulf@paxon.app>
