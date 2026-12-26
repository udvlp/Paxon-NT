Look for what you see. If it is not here, the last section of the page in question helps, or [a report to us](page:help#report).

## When connecting {#connecting}

It stays at **Connecting...**
:   Nobody answers. Look at the [monitor](page:monitor) with `F12`: if there are only red lines, the other station does not hear
    you. Check frequency, callsign and SSID, then the device.

»Link failure. Disconnected from …«
:   Ten attempts without an answer. The same causes, or the path has got worse in the middle of the connection.

»Busy. Disconnected from …«
:   The other station has refused: it is full, does not know the SSID or does not admit you. Try again later.

»No device available.«
:   None is entered under **Tools › Settings › Devices**. Begin with [Which device do I need?](page:choose-device)

»All channels are busy.«
:   End a connection, or set more **Channels** under **Tools › Settings › General**.

»No free SSID available.«
:   You are already connected there with all the SSIDs ticked. Tick more of them at your callsign.

## With the device {#devices}

The reason is under **Tools › Settings › Devices** in the column **Status**.

»No serial port entered«
:   Open the **Properties** and choose the serial port.

»COM3: …« or »/dev/ttyUSB0: …«
:   Paxon cannot open the port; behind it is what your system says. If it does not exist, the adapter is not plugged in or has
    another name now. »Access is denied« means on Windows: another program is using it. On Linux you do not have
    [the right](page:devices#serial-ports).

»TNC not responding«
:   Check power, cable and baud rate, and whether the kind of device is right: Hostmode and KISS are different things.

»… in use by another device with other settings«
:   Two devices in Paxon use the same port with different baud rates. Set both alike.

»Sound device … not found«
:   The sound card is missing or has another name, see [Sound card as modem](page:soundmodem#trouble).

»No remote station entered«, »Address … not found«
:   Check the address of the [AXUDP](page:axudp#trouble) device.

»The server does not answer (check user and password)«
:   The program with the [AGWPE](page:agwpe#trouble) interface is not running, or it demands a login.

»Direwolf« does not get ready
:   Start Dire Wolf first, and check whether its line `KISSPORT` says 8001. Paxon tries again every five seconds.
    More is under [Direwolf](page:direwolf#trouble).

## In daily use {#daily}

Accented letters are garbage
:   Change **Connection › Character set** for this connection, see [Reading and writing](page:reading-writing#charset).

Everything I write is there twice
:   The other station sends your lines back. Switch off **Connection › Local echo**.

The monitor is empty
:   Is there a filter in its status bar? If not, your device hears nothing.

Paxon does not answer to `//help`
:   The other station is taken for a mailbox or a digipeater. Set its type to **Terminal**, see
    [Stations](page:stations#general).

A file does not arrive
:   See [Receiving files](page:receive-files#trouble).

## Questions {#questions}

Can I use Paxon 3 and Paxon NT side by side?
:   Installed yes, but not at the same time on the same TNC. See [Coming from Paxon 3](page:from-paxon3).

What does Paxon NT cost?
:   Nothing. It is free software, the source is on [GitHub](https://github.com/udvlp/Paxon-NT).

What is `paxon-core`?
:   The part of Paxon without a window that serves devices and connections. It starts and ends with the program; you need not
    care about it.

Does Paxon send anything to the Internet?
:   Only what you send over [AXUDP](page:axudp) and similar devices and, if you agree, the question for
    [new versions](page:updates).

Is there a Paxon for the phone?
:   Yes, the app Paxon Remote works with the Paxon on your computer. It will get a page of its own later.

## Terms {#glossary}

APRS
:   Positions, weather and short messages as a beacon to everybody.

AX.25
:   The protocol of packet radio: what packets look like and how they are confirmed.

Digipeater
:   An automatic station at a good location that passes packets on. Also »digi«, in a network »node«.

Frame
:   A single packet.

HAMNET
:   A network of the radio amateurs, built like the Internet, but over the air.

Mailbox
:   A computer that keeps messages for everybody. Also »BBS«.

PTT
:   The button on the microphone, here: the line with which the computer switches the transmitter on.

SSID
:   The number after the callsign, 0 to 15. It tells several stations of the same amateur apart.

Sysop
:   The operator of a digipeater or a mailbox.

TNC
:   A modem for packet radio, between computer and radio.

TXDELAY
:   The short time after switching the transmitter on before the data come.

## Reporting a problem {#report}

1. See under **Info › About** which version you have.
2. Under **File › Backup**, save a [diagnosis package](page:backup#diagnosis).
3. Describe on [GitHub](https://github.com/udvlp/Paxon-NT/issues) what you did, what you expected and what happened, with the
   exact wording of the message.

Do not attach the diagnosis package there: anybody could read the callsigns and addresses in it. Just say that you have it.
