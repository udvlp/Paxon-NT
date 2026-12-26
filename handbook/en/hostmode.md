In host mode the TNC runs the connections itself: it calls, acknowledges and repeats. Paxon only gives it commands and text.
Take this device for a TNC2, TNC3 or PTC-II with »The Firmware« or the software by WA8DED if you want to go on using it the way
you always did.

## Host mode or KISS? {#or-kiss}

| | Host mode | [KISS](page:kiss) |
|---|---|---|
| who runs the connection | the TNC | Paxon |
| connections at once | as many as the TNC has channels | as many as Paxon has channels |
| AX.25 2.2, setting times | what the TNC can do, with its commands | in Paxon on the page [**AX.25**](page:ax25) |
| [Link inspector](page:ax25#inspector) | only some of the values | all values |

If you have the choice, take KISS. »The Firmware« can do both.

## Suitable devices {#hardware}

| Device | Note |
|---|---|
| TNC2, for example TNC2C and TNC2H | with »The Firmware« or WA8DED in the EPROM |
| TNC3, for example TNC3S | has host mode from the factory |
| SCS PTC-II, PTC-IIpro, PTC-IIe, PTC-IIusb | With the PTC-II, Pactor is a radio channel in Paxon too. |
| SCS Tracker and DSP TNC | a serial port on the USB cable |

These are examples from what the makers say; not every one of them has been tried with Paxon NT.

Not suitable are TNCs whose host mode is one of the maker's own: those by Kantronics (KPC-3, KAM) and the PK-232 by AEA. Take
[KISS](page:kiss) for them.

## What you need {#needs}

- a TNC with host mode. A TNC2 with the software by TAPR has none; take KISS for it.
- a serial port or a USB adapter,
- the baud rate the TNC is set to, often 9600 or 38400.

## Setting it up in Paxon {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `Hostmode`.
2. Choose the **Port**. What it is called is under [Managing devices](page:devices#serial-ports).
3. Choose the **Baud rate** of the TNC. 38400 is preset.
4. Click **OK** and then **Apply**.

Paxon switches the TNC to host mode itself and gives its channels your callsigns. The status shows »Switching to hostmode«
meanwhile, and **Ready** at the end.

## Commands to the TNC {#init}

Under **Initialization** are commands the TNC gets at every start, under **Deinitialization** those for the end. Write one in each
line, without `Esc` in front. With »The Firmware« they are for example:

| Line | Meaning |
|---|---|
| `T 25` | TXDELAY 250 milliseconds |
| `P 63` | persistence |
| `W 10` | slot time 100 milliseconds |
| `O 4` | at most 4 packets at once |

Paxon leaves out commands that begin with `C`, `D`, `I`, `M`, `Q` or `Y`, because it takes care of connections, callsigns, monitor
and the number of channels itself. What the TNC says to the others is in the monitor.

## Checking {#check}

The status is **Ready**, and with `F12` you see in the [monitor](page:monitor) what the TNC hears. It shows only what the TNC
reports; packets of other protocols are often missing.

## It does not work? {#trouble}

»TNC not responding«
:   Check power and cable. Mostly the baud rate is wrong: on the TNC2 you set it with switches.

It stays at »Switching to hostmode«
:   The TNC does not know the command for it. It has software without host mode, or it is still in KISS mode. Switch it off and on
    again; if that does not help, take a [KISS](page:kiss) device.

A call is refused although channels are free in Paxon
:   The TNC has fewer channels than Paxon, often only four with older software.
