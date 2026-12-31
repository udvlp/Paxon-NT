Messages and common symptoms with their causes. What is specific to a device is at the end of its page.

## Program start {#start}

»Paxon cannot start (…)«
:   The brackets contain the cause. **Open the log** shows the messages before it, **Try again** starts once more. If neither helps, create
    a [diagnosis package](page:backup#diagnosis) and [report the error](page:help#report).

»The installation of Paxon is incomplete: … is missing.«
:   The window needs a second program in the same folder. It was not unpacked or was moved, or a virus scanner removed it.
    [Install](page:install) Paxon again.

»The data folder … is already in use«
:   Another Paxon uses the same folder, for example in the session of another user or with a second settings file in the same folder. Exit
    it, or put the second [settings file](page:reference#command-line) into a folder of its own.

»Paxon already runs on this computer in a newer version«
:   Two versions are installed on the computer, for example an old AppImage beside a package. Start the newer one or
    [update](page:updates) the older one.

Paxon starts without your settings
:   The settings file could not be read. Paxon has set it aside as `paxon.toml.broken` and begins with the defaults. Restore a
    [backup](page:backup#restore), or correct the file and rename it back while Paxon is not running.

## Connecting {#connecting}

**Connecting...** without a result
:   The `SABM` remains unanswered. Check in the [monitor](page:monitor) whether you receive the remote station, then frequency, shift,
    callsign with SSID, PTT and deviation.

»Link failure. Disconnected from …«
:   The tries are used up because the remote station no longer acknowledged.

»Busy. Disconnected from …«
:   The remote station refused with `DM`: no free channel, unknown SSID or access blocked.

»No device available.«
:   There is no device under **Tools › Settings › Devices**, see [Choosing a device](page:choose-device).

»All channels are busy.«
:   End a connection or raise the number of **Channels** under **Tools › Settings › General**.

»No free SSID available.«
:   Connections to this remote station already exist with all SSIDs enabled. Enable more of them at the callsign.

## Devices {#devices}

The cause is under **Tools › Settings › Devices** in the column **Status**.

»No serial port entered«
:   Choose the serial port in the **Properties**.

»COM3: …« or »/dev/ttyUSB0: …«
:   The port cannot be opened; the message of the operating system follows. Either it is missing, another program is using it (Windows:
    »Access is denied«), or on Linux the [permission](page:devices#serial-ports) is missing.

»TNC not responding«
:   Check power supply, cable, baud rate and whether the kind of device matches the firmware of the TNC.

»… in use by another device with other settings«
:   Two devices use the same port with different baud rates or RTS/CTS handshake.

»Sound device … not found«
:   The sound card is missing or has another name, see [Soundmodem](page:soundmodem#trouble).

»No remote station entered«, »Address … not found«
:   Check the address of the [AXUDP](page:axudp#trouble) device.

»The server does not answer (check user and password)«
:   The [AGWPE](page:agwpe#trouble) server is not running or requires a login.

»KISS over TCP« does not become ready
:   Dire Wolf is not running, or its `KISSPORT` differs from the port entered, see [KISS over TCP](page:direwolf#trouble).

## Operation {#daily}

Accented letters are displayed wrongly
:   Change **Connection › Character set** for the connection, see [Character set](page:reading-writing#charset).

Your own text appears twice
:   The remote station sends an echo. Switch off **Connection › Local echo**.

The monitor stays empty
:   Check the filter in its status bar, then squelch, level and port of the device.

`//help` is not answered
:   The remote station is classified as a mailbox or digipeater. Set its type to **Terminal**, see [Stations](page:stations#general).

A file is not received
:   See [Receiving files](page:receive-files#trouble).

The window is too small or too large on Linux
:   Wayland uses the scale of the display, X11 the font resolution `Xft.dpi` of the desktop (120 is 125 %, 192 is 200 %), without it 100 %.
    The environment variable `WINIT_X11_SCALE_FACTOR` sets the factor, `2` for example; with `randr` it follows the size of the display.
    `paxon.log` names the factor and its origin.

## General questions {#questions}

Running in parallel with Paxon 3
:   Both programs can be installed and run at the same time, but cannot use the same port. See
    [Moving from Paxon 3](page:from-paxon3).

Licence
:   Paxon NT is free software, the source is on [GitHub](https://github.com/udvlp/Paxon-NT).

`paxon-core`
:   The process that serves devices and connections. It starts and ends with the program.

Data sent to the Internet
:   Only through devices like [AXUDP](page:axudp), when looking for [new versions](page:updates#automatic) and, if set up, to a
    [Paxon on another computer](page:remote-overview). The manual is opened by your browser.

Mobile devices
:   The app Paxon Remote operates a Paxon on another computer.

Paxon in the browser
:   The window also runs in a desktop browser and then operates a Paxon on another computer; see
    [The window in the browser](page:browser).

## Abbreviations {#glossary}

AFSK, FSK
:   (Audio) frequency shift keying. AFSK shifts audio tones (300 and 1200 bit/s), FSK by G3RUH the carrier directly (9600 bit/s).

DAMA
:   Demand assigned multiple access: the digipeater assigns the channel to the stations by polling.

DCD
:   Data carrier detect, the detection of a busy channel.

FEC
:   Forward error correction, in packet radio FX.25 and IL2P.

FRACK, T1
:   Time to wait for an acknowledgement before repeating.

HAMNET
:   IP network of the radio amateurs on radio links of their own.

Maxframe
:   Highest number of unacknowledged I frames.

Persistence, slot time
:   p-persistent channel access: on a free channel, transmission starts with the probability (persistence + 1) / 256, otherwise the decision
    is made again after a slot time.

SRTT
:   Smoothed round trip time; Paxon derives T1 from it.

TXDELAY, TXTAIL
:   Time between keying and the first frame, and after the last one.

## Reporting errors {#report}

1. Note the version under **Info › About**.
2. Under **File › Backup**, save a [diagnosis package](page:backup#diagnosis).
3. On [GitHub](https://github.com/udvlp/Paxon-NT/issues), describe the steps, the expected and the actual behaviour, and the exact wording
   of the message.

The diagnosis package contains callsigns and addresses and does not belong in a public report. Just mention that it is available.
