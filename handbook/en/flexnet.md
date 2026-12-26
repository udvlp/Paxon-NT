PC/FlexNet is a program for Windows by DK7WJ that does packet radio in the background. If it runs on your computer, Paxon uses
its radio channels, and other programs can do so at the same time.

If you have no FlexNet yet, you do not need it for Paxon: nearly everything it drives, Paxon can drive
[itself](page:choose-device#have).

## Suitable devices {#hardware}

Everything there is a driver for FlexNet32 for. It is worthwhile for modems Paxon does not drive itself:

| Device | Driver in FlexNet |
|---|---|
| BayCom modem on the serial port, 1200 baud | `SER12` |
| BayCom modem on the printer port, 9600 baud | `PAR96` |
| USCC card and EPP adapter by BayCom | `USCC`, `EPP` |
| YAM modem | `YAM` |

These modems need real ports; on a USB adapter most of them do not run. Whether their driver still works on a Windows of today
you have to try.

## What you need {#needs}

- Windows. On macOS and Linux the device does not exist.
- FlexNet32, installed and set up with at least one channel. It is not a part of Paxon.

## Setting it up in Paxon {#setup}

1. Check in FlexNet itself whether your channels are running.
2. Choose **Tools › Settings › Devices**, click **Add** and choose `PC/FlexNet`.
3. Click **OK** and then **Apply**. There is nothing to set.
4. If Windows asks whether `paxon-flexnet.exe` may make changes, say yes.

FlexNet can only be loaded with administrator rights. The small helper program gets them, Paxon itself runs without.

## Checking {#check}

Open the **Properties** of the device once more: the version of FlexNet is at the top, its radio channels are under **Channels**.
The dialog **Connect** offers the same channels.

If FlexNet itself has connections to digipeaters, it finds the ways to distant stations on its own. Choose the channel without a
number for that.

## Settings {#settings}

You set TXDELAY, baud rates and everything else in FlexNet, not in Paxon. The page **AX.25** is missing here too, and the
[link inspector](page:ax25#inspector) shows only some of the values.

## It does not work? {#trouble}

»DLL not found«
:   Paxon looks for `flxapi32.dll` where FlexNet is installed. Install FlexNet again, or set the environment variable `flexnet`
    to its folder and restart Paxon.

»FlexNet needs administrator rights; the request was declined«
:   You said no to the question of Windows. Under **Devices**, take away the check mark in front of FlexNet, click **Apply**, set
    it again and click **Apply** once more.

»FlexNet helper not found«
:   `paxon-flexnet.exe` is missing next to Paxon. Install Paxon again.

»FlexNet is available on Windows only«
:   Set up your TNC or radio here with one of the [other devices](page:choose-device#have).

The list **Channels** is empty
:   No channel is set up in FlexNet.
