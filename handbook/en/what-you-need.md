Packet radio is text over the air: a computer cuts what you write into small packets, the radio transmits them, and the
other station confirms each one. If a packet gets lost, the computer sends it again. That is why the text is complete
when it arrives. Digipeaters on hills and towers pass packets on where the direct path is too long, and mailboxes keep
messages for reading later. Some digipeaters can be reached over the internet as well.

![From the computer through the radio to the digipeater and the mailbox](drawing:station)

## Licence and callsign {#licence}

Packet radio uses amateur radio frequencies. To transmit you need an amateur radio licence and a callsign of your own;
it is in every packet you send. That goes for connections over the internet as well, because the other station may pass
them on to a radio frequency.

Whether you may listen without a licence depends on your country. The [monitor](page:main-window#monitor) shows what is
going on on the frequency, even if you never transmit.

## The computer {#computer}

An ordinary PC or Mac will do, and so will a Raspberry Pi. Paxon runs on Windows from Windows 7, on macOS from version
11 and on Linux. The computer does not have to be fast.

## The link to the radio {#device}

Between computer and radio there is something that turns text into tones and back. There are two ways to do it:

*Sound card*
:   The computer makes the tones itself. You need a cable or a small interface between sound card and radio. Many newer
    radios have the sound card built in and need nothing but a USB cable.

*TNC*
:   A device of its own does the conversion. If you still have one from earlier days, you can nearly always go on using
    it.

It even works without a radio: with a connection over the internet to a digipeater whose operator enters you there.
The page [Which device?](page:choose-device) sorts out what suits you.

## Somebody at the other end {#other-station}

You need a digipeater, a mailbox or a friend within range. Ask in your local club for the frequency of the nearest
digipeater and its speed: mostly 1200 bit/s, sometimes 9600.

Once you have found it, set the frequency on your radio and listen. Short scratchy bursts are packets.

## Next {#next}

Next, Paxon goes onto your computer: [Install](page:install). If you have been using Paxon 3, read
[Moving from Paxon 3](page:from-paxon3) afterwards; much is set up already then.
