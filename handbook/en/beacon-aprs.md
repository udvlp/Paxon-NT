Beacons are sent as UI frames, once or periodically, as text or as an APRS position.

## Text beacon {#text}

1. Choose **Connection › Beacon** and, in the list of beacons, **New**.
2. Choose the radio channel under **Channel**, and the callsign below it.
3. Leave the kind at **Text** and enter the text.
4. **Send** sends the beacon once.

**Destination and digipeaters** contains the destination, preset to `BEACON`, followed by the digipeater path if needed, as when
[connecting](page:connecting#path).

## APRS position {#aprs}

In Europe, APRS mostly runs on 144.800 MHz with 1200 bit/s AFSK.

![A beacon as an APRS position](scene:beacon)

1. Choose **Connection › Beacon**, **New** and then **APRS position**.
2. Under **Position**, enter the locator, `JO40IC` for example, or coordinates like `50.1100 8.6800`. With the locator only the centre
   of the square is sent, if the exact location is not to be published.
3. Choose **Symbol** and **Comment**.
4. Check the preview of the frame and click **Send**.

The path is preset to `APRS WIDE2-1`, one repeat by a digipeater. For mobile and portable stations with low power,
`APRS WIDE1-1 WIDE2-1` is usual. Longer paths load the channel unnecessarily.

Use a different SSID for APRS than for connections.

## Sending periodically {#repeat}

**Repeat every** sets the interval, 1 to 1440 minutes. For fixed stations 30 minutes are appropriate, for text beacons rather more.

A symbol at the right of the menu bar indicates active beacons. The list under **Connection › Beacon** contains all periodic beacons
with their last and next transmission. The box switches a beacon on and off; **New**, **Edit** and **Delete** manage the entries.

Beacons end with the program; if Paxon goes on without a window [in the background](page:connecting#quit), they are still sent.
**Keep sending after a restart** continues them at the next start. In both cases the transmitter operates unattended.

If a beacon has waited for a free channel for more than a minute with soundmodem, AATiS modem, 6PACK, TNC7multi or PR430, this transmission is skipped.

## Variables {#variables}

Text and comment are evaluated again for every transmission:

| Variable | Value |
|---|---|
| `%T`, `%D` | time, date |
| `%C` | own callsign |
| `%V`, `%U` | version and uptime of Paxon |
| `%(weather.txt)` | first line of the file `weather.txt` in the folder `Beacons` beside the settings file |
| `%%` | percent sign |

::: since 4.0.4069
| Variable | Value |
|---|---|
| `%M` | callsigns with mail waiting in the built-in mailbox, else `none` |
:::

If the file is missing or its first line is empty, the transmission is skipped; the list shows the reason.

## Receiving APRS {#others}

The [monitor](page:monitor) decodes APRS frames:

- positions with locator, course and altitude, also with the extra decimals from `!DAO!`,
- power, antenna and range (`PHG`, `RNG`),
- status and radio of Mic-E stations, raw NMEA sentences of GPS receivers,
- objects, messages, weather and telemetry, the latter with the values as sent.

There is no map display; an [APRS program can be run through Paxon](page:other-programs) for that.

::: more
UI frames are sent by hand through the monitor: with the monitor selected, **Connect** sets destination and path.
:::
