Packet radio carries data with the AX.25 protocol. On a connection, layer 2 secures the path: the remote station acknowledges every
I frame, and missing frames are repeated. Without a connection, UI frames are sent, for beacons and APRS for example; they are not
acknowledged.

![From the computer through the radio to the digipeater and the mailbox](drawing:station)

## Callsign {#licence}

Every frame carries the callsign of its sender. A valid callsign is required over [AXUDP](page:axudp) too, as the remote station may
pass the connection on to a radio channel.

Receiving alone works without a callsign entered; the [monitor](page:monitor) shows all frames on the channel.

## Computer {#computer}

Paxon runs on Linux, on macOS from version 11 and on Windows from Windows 7 SP1, and on a Raspberry Pi as well. No particular
computing power is needed, not even for the soundmodem. On Linux the window needs X11 or Wayland.

## Access to the radio channel {#device}

*Sound card*
:   Paxon modulates and demodulates itself: AFSK at 300 and 1200 bit/s, FSK (G3RUH) at 9600 bit/s. It takes an audio connection with
    PTT, through an interface or the USB sound card in the transceiver.

*TNC*
:   Modem and HDLC are in the TNC. 6PACK, KISS and host mode are supported, among others.

*IP*
:   AXUDP carries AX.25 frames over the Internet or HAMNET to a digipeater, without a radio of your own.

Which kind of device goes with which hardware is under [Choosing a device](page:choose-device).

## Remote station {#other-station}

For the first connection you need a digipeater or mailbox within range, with its frequency, shift and data rate. On 2 m, 1200 bit/s
AFSK is usual, on 70 cm also 9600 bit/s FSK.
