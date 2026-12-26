A *beacon* is a short text to everybody, without a connection. With it you show that you are there, or, as an APRS position,
where you are.

## Sending a beacon {#text}

1. Choose **Connection › Beacon**.
2. Under **Channel**, choose what it goes out on, and choose your callsign.
3. Leave the choice at **Text** and write a short line.
4. Click **Send**. That sends it once.

**Destination and digipeaters** says `BEACON`; `CQ` is just as common. Write digipeaters after it, as when
[connecting](page:connecting#path).

## The position for APRS {#aprs}

APRS stations show each other on the map. In Europe they mostly work on 144.800 MHz with 1200 bit/s.

![A beacon as an APRS position](scene:beacon)

1. Choose **APRS position**.
2. Under **Position**, enter your locator, `JO40IC` for example, or coordinates like `50.1100 8.6800`. The locator is
   approximate; that is often enough and does not give away your house.
3. Choose a **Symbol** and write a short **Comment**.
4. Check below what Paxon makes of it.
5. Click **Send**.

The destination is now `APRS WIDE2-1`: one digipeater is to pass the beacon on. For a portable radio with little power
`APRS WIDE1-1 WIDE2-1` is right. Do not take more, or you occupy the frequency for everybody.

If you use the same callsign for APRS as for connections, give it a different SSID.

## Sending regularly {#repeat}

Tick **Repeat every** and enter the minutes. For a fixed place 30 are enough, for a beacon with text rather more.

As long as the beacon runs, there is a sign for it at the right of the menu bar. **Connection › Beacon** once more then shows
the list of your beacons: when each went out last and when it goes out next. The box before a beacon switches it off and on
again; **New** adds another one, **Edit** and **Delete** are for the one selected.

When Paxon exits, the beacon ends too, and it does not begin by itself at the next start. If it is to, tick **Keep sending
after a restart**. Remember that your transmitter then also sends while you are not at the computer.

## Text that changes {#variables}

In the text and the comment, Paxon puts the current value in each time it sends:

| In the text | becomes |
|---|---|
| `%T`, `%D` | time, date |
| `%C` | your callsign |
| `%V`, `%U` | version of Paxon and how long it has been running |
| `%(weather.txt)` | the first line of the file `weather.txt` in the folder `Beacons` beside the settings file |
| `%%` | a percent sign |

If the file is missing or its first line is empty, the beacon is not sent. The list tells you so.

## Seeing others {#others}

The [monitor](page:monitor) translates the APRS packets of other stations: position with locator, course, weather, messages.
Paxon does not show a map.

::: more
For messages over APRS select the monitor channel and open **Connect**: there you set a destination that you write to without
a connection.
:::
