Paxon uses the radio channels of a PC/FlexNet installation (FlexNet32 by DK7WJ) on Windows. Layer 2 runs in FlexNet; other FlexNet
applications can work in parallel.

Installing FlexNet just for Paxon is usually not worthwhile, as Paxon drives most modems and TNCs [directly](page:choose-device#have).

## Suitable devices {#hardware}

All devices with a driver for FlexNet32. That makes sense for modems Paxon does not support directly:

| Device | FlexNet driver |
|---|---|
| BayCom modem on the serial port, 1200 baud | `SER12` |
| BayCom modem on the parallel port, 9600 baud | `PAR96` |
| USCC card and EPP adapter by BayCom | `USCC`, `EPP` |
| YAM modem | `YAM` |

These drivers access the hardware directly and mostly do not run with USB adapters. Whether they still work on a current Windows has to be
checked in each case.

## Requirements {#needs}

- Windows; the kind of device is not available on Linux and macOS,
- FlexNet32 with at least one channel set up. It is not part of Paxon.

## Setting up {#setup}

1. Check in FlexNet that the channels work.
2. Choose **Tools › Settings › Devices**, click **Add** and choose `PC/FlexNet`.
3. Click **OK** and then **Apply**.
4. Confirm the prompt of the User Account Control for `paxon-flexnet.exe`.

The FlexNet kernel can only be loaded with administrator rights. Only the helper program gets them, not Paxon.

## Checking {#check}

The **Properties** show the FlexNet version and, under **Channels**, the radio channels the dialog **Connect** offers as well.

If FlexNet runs links to digipeaters of its own, it does the routing to distant destinations. Choose the channel without a number for that.

## Settings {#settings}

All parameters but the [name](page:devices#name) are set in FlexNet. There is no page **AX.25**, and the
[link inspector](page:ax25#inspector) shows only some of the values.

## Troubleshooting {#trouble}

»DLL not found«
:   `flxapi32.dll` is missing in the FlexNet folder. Reinstall FlexNet, or set the environment variable `flexnet` to its folder and restart
    Paxon.

»FlexNet needs administrator rights; the request was declined«
:   Under **Devices**, switch the device off, click **Apply**, switch it on again and click **Apply** once more.

»FlexNet helper not found«
:   `paxon-flexnet.exe` is missing in the program folder. Reinstall Paxon.

»FlexNet is available on Windows only«
:   Use one of the [other kinds of device](page:choose-device#have).

The list **Channels** is empty
:   No channel is set up in FlexNet.
