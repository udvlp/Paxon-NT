A *device* is a way out: a sound card, a TNC or a connection over the network. This page has what goes for all of them. Which
one is right for you is told by [Which device do I need?](page:choose-device)

![The list of devices: two are ready, one has an error](scene:devices)

## Adding a device {#add}

1. Choose **Tools › Settings › Devices** and click **Add**.
2. Choose the kind of device and confirm. Its properties open.
3. Enter what its page in the manual says and click **OK**.
4. Click **Apply**. Only now does Paxon open the device, and the column **Status** has the result.

**Properties** or a double click opens the entries again. If you take away the check mark in front of a device, it stays in the
list but is off.

## The status {#status}

| Status | Meaning |
|---|---|
| **Ready** | everything is fine |
| **Error** | the reason is behind it, see [If something does not work](page:help#devices) |
| **Disabled** | the check mark is missing |
| **Inactive** | newly entered, but not opened with **Apply** yet |

The antenna symbol at the right of the menu bar shows the same in short: a green dot if all are ready. A click on it takes you
here.

»Ready« means that Paxon could open the device. Whether anybody hears you only the [monitor](page:monitor) will show.

## Order {#order}

With the arrow buttons below the list you move a device. In this order the devices are in the dialog **Connect**, and in the
monitor every line begins with the number of the device: `0` is the first.

## Several devices {#several}

Up to 32 devices run at the same time. Some may even share something:

- several AXUDP devices the same UDP port, each for a different remote station,
- several KISS devices the same serial port, each with its own **KISS port**,
- several soundmodems the same sound card, a radio on the left and one on the right perhaps.

Two programs, however, cannot use a serial port at the same time. Exit the other one first.

## What is my serial port called? {#serial-ports}

Paxon offers those present in the list. Unplug the adapter and plug it in again: the name that goes and comes back is the
one.

| System | Example |
|---|---|
| Windows | `COM3` |
| macOS | `/dev/cu.usbserial-1420` |
| Linux | `/dev/ttyUSB0`, `/dev/ttyACM0` |

On Linux an ordinary user often may not open them. This command allows it on Debian, Ubuntu and Fedora; log in again
afterwards:

```
sudo usermod -aG dialout $USER
```

On Arch Linux the group is called `uucp`.

## The page »AX.25« {#ax25}

Nearly every device has a second page **AX.25** with times and counters. The defaults are good for radio and
Internet. What each value does and when a change helps is under [AX.25 and link inspector](page:ax25).

## Calibrating {#calibrate}

Some TNCs transmit a test signal on request, with which you set the deviation at the radio. Select the device and click
**Calibrate**. After a minute it ends by itself, with **Stop** sooner.

The button is grey if the selected device does not run or cannot do this. It works with [6PACK](page:sixpack#calibrate), SRP and the PR430.
With the soundmodem you choose the [test signal](page:soundmodem#test-signals) after the click.

## Removing {#remove}

Select the device and click **Remove**. Connections on it end with **Apply**.
