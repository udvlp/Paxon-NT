In Paxon, a *device* is an access to a radio channel or to a remote station on the network: sound card, TNC, data radio, another
program or an IP link. Every kind of device has a page of its own with requirements, suitable hardware and parameters.

## Common configurations {#easy}

*Transceiver without a TNC*
:   [Soundmodem](page:soundmodem). For transceivers with a USB sound card the USB cable is sufficient, otherwise an interface with
    PTT control is needed.

*Existing TNC*
:   [6PACK](page:sixpack), if there is firmware for it, otherwise [KISS](page:kiss). Layer 2 then runs in Paxon.

*No digipeater within radio range*
:   [AXUDP](page:axudp) over the Internet or HAMNET. The operator of the digipeater has to enter the link there.

## Hardware and kind of device {#have}

The kind of device is chosen under **Tools › Settings › Devices** with **Add**.

::: since 4.0.4070
For every kind of device, the dialog says which hardware or programs it is for and what it requires.
:::

| Hardware or remote end | Kind of device |
|---|---|
| Transceiver with USB sound card, or sound card interface | `Soundmodem`, see [Soundmodem](page:soundmodem) |
| TNC with 6PACK, single or in a ring | `6PACK`, see [6PACK](page:sixpack) |
| TNC2, TNC3, NinoTNC, Mobilinkd and other TNCs with KISS | `KISS serial`, see [KISS TNC](page:kiss) |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | `KISS serial`, see [Kenwood](page:kiss#kenwood) |
| Digipeater over the Internet or HAMNET | `AXUDP`, see [AXUDP](page:axudp) |
| Users from any address, at your own digipeater | `AXUDP user access`, see [AXUDP user access](page:axudp-users) |
| TNC2 or TNC3 with WA8DED host mode | `Hostmode`, see [Host mode TNC](page:hostmode) |
| PACTOR modem by SCS: DR-9400, DR-7x00, PTC-II | `SCS PACTOR/PR`, see [PACTOR with SCS modems](page:pactor) |
| USB modem AS296 or AS607 by AATiS | `AATiS`, see [AATiS modems](page:aatis) |
| PR430, Quansheng UV-K5 V3 with Paxon-Modem | `PR430`, see [PR430 and UV-K5 V3](page:pr430) |
| TNC7multi in its position for FlexNet | `TNC7multi`, see [TNC7multi](page:tnc7multi) |
| Dire Wolf and other programs with KISS over TCP | `KISS over TCP`, see [KISS over TCP](page:direwolf) |
| Programs with an AGWPE interface | `AGWPE`, see [AGWPE](page:agwpe) |
| FlexNet32 on Windows | `PC/FlexNet`, see [PC/FlexNet](page:flexnet) |
| Remote end that supports AXIP only | `AXIP`, see [AXIP](page:axip) |
| TNC ring with TRKISS | `SRP`, see [SRP ring](page:srp) |
| TNC4e on the network | `IPKISS`, see [IPKISS](page:ipkiss) |

If a TNC supports several modes, 6PACK is preferable to KISS, and KISS to host mode. With 6PACK the TNC reports DCD and transmit state in
real time. Only with 6PACK and KISS are all AX.25 parameters, AX.25 2.2 and the complete display in monitor and link inspector available.

## Several devices {#several}

Up to 32 devices run at the same time. The radio channel is chosen when connecting. What several devices can share is under
[Managing devices](page:devices#several).
