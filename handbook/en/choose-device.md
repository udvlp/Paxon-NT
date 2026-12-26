To Paxon a *device* is the way out: a sound card, a TNC or a connection over the network. Here you find out which one you
need. Trying does no harm, you can remove every device again.

## The two easiest ways {#easy}

*You have a radio and a digipeater within range.*
:   Take the [sound card as a modem](page:soundmodem). With a radio that has a USB sound card of its own a USB cable is
    all it takes; otherwise you need a small interface.

*You have no radio at the computer, or no digipeater within range.*
:   Take [AXUDP](page:axudp), the connection over the internet or HAMNET. For that you need a digipeater whose operator
    enters you there. Write to them and name your callsign.

## I have … {#have}

You choose the name in the right column under **Tools › Settings › Devices** after a click on **Add**.

| What you have | Device in Paxon |
|---|---|
| Radio with a sound card or an interface | `Soundmodem`, see [Sound card as a modem](page:soundmodem) |
| TNC2, TNC3, NinoTNC, Mobilinkd and the like | `KISS`, see [KISS TNC](page:kiss) |
| Kenwood TH-D72, TH-D74, TH-D75 or TM-D710 | `KISS`, see [Kenwood](page:kiss#kenwood) |
| Digipeater that accepts you over the internet or HAMNET | `AXUDP`, see [AXUDP](page:axudp) |
| Dire Wolf or another program with KISS over TCP | `Direwolf`, see [Direwolf](page:direwolf) |
| a program with an AGWPE interface | `AGWPE`, see [AGWPE](page:agwpe) |
| TNC with 6PACK | `6PACK`, see [6PACK](page:sixpack) |
| TNC with host mode, for example a PTC-II or a TNC2 with »The Firmware« | `Hostmode`, see [Host mode TNC](page:hostmode) |
| PR430 radio, or Quansheng UV-K5 V3 with Paxon-Modem | `PR430`, see [PR430 and UV-K5 V3](page:pr430) |
| USB modem AS296 or AS607 by AATiS | `AATiS`, see [AATiS modems](page:aatis) |
| FlexNet32 on Windows | `PC/FlexNet`, see [PC/FlexNet](page:flexnet) |
| remote station that can only do AXIP | `AXIP`, see [AXIP](page:axip) |
| several TNCs with TRKISS in a ring | `SRP`, see [SRP ring](page:srp) |
| TNC4e on the network | `IPKISS`, see [IPKISS](page:ipkiss) |

Each of these pages names further suitable devices.

If you can choose between KISS and host mode, take KISS: Paxon then does the work itself, and you see everything in the
monitor.

## Several devices {#several}

You can use several devices at once, a radio and two connections over the internet perhaps. Paxon then listens on all of
them, and when you connect you choose under **Channels** what you call on. More about that is under
[Managing devices](page:devices).

## Next {#next}

Set up your device by its page. When the dot at the antenna symbol at the right end of the menu bar turns green,
everything is ready for [the first connection](page:first-connection).
