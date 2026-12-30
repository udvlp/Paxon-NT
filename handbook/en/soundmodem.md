The soundmodem modulates and demodulates in software through a sound card. HDLC, channel access and layer 2 run in Paxon; neither a TNC
nor another program is needed.

| Mode | Modulation | Use |
|---|---|---|
| 300 bit/s | AFSK, 1600/1800 Hz | HF |
| 1200 bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 bit/s | FSK (G3RUH) | 70 cm |

## Requirements {#needs}

- *Transceiver with a USB sound card*: USB cable.
- *Other radios*: interface with a USB sound card and PTT circuit, Digirig or SignaLink USB for example, with a suitable cable.

At 1200 bit/s the speaker and microphone jacks are sufficient. 9600 bit/s requires a data jack with direct access to discriminator and
modulator, without de-emphasis and pre-emphasis, and a sound card with a sample rate of at least 38400 Hz.

![Audio in both directions and PTT line](drawing:sound-card)

## Suitable devices {#hardware}

| Device | **PTT** |
|---|---|
| Icom IC-705, IC-7300, IC-9700 | `CI-V` over the USB cable |
| Yaesu FT-991A, Kenwood TS-590SG and others with a USB sound card | `RTS` or `DTR`, depending on the menu setting of the transceiver |
| SignaLink USB | **none** (VOX in the interface) |
| Digirig Mobile | `RTS` |
| AIOC for handhelds by Baofeng, Quansheng and the like | `CM108` |
| DRA series and RA-35 by Masters Communications | `CM108` |

This information is based on the manufacturers' documents; not every device has been tried with Paxon NT.

## Setting up {#setup}

1. Choose **Tools › Settings › Devices**, click **Add** and choose `Soundmodem`.
2. Under **Input (recording)** and **Output (playback)**, choose the sound card of the interface, not the default device of the system;
   otherwise system sounds go on the air as well.
3. Choose the **Mode**.
4. Under **PTT**, choose how the transmitter is keyed.
5. Click **OK** and then **Apply**.

![The properties of the soundmodem](scene:soundmodem)

## PTT {#ptt}

| **PTT** | Keying |
|---|---|
| **none** | VOX in the interface or radio |
| `RTS`, `DTR` | control line of a serial port, selected under **PTT port** |
| `CM108` | GPIO pin of a USB sound chip of the CM108 family; **GPIO** 3 is usual |
| `CI-V` | CAT command to Icom transceivers; address and baud rate as set in the transceiver |

CI-V has been tried with the IC-9700.

## Receive level {#receive-level}

The page **Reception** of the properties shows level and statistics of the running demodulator:

![The reception is set well](scene:soundmodem-reception)

**Recording level** judges the level (»too low«, »good«, »overdriven«); below it are whether the channel is free or busy and how many frames
were received, corrected by FEC and damaged. The list of devices shows this in short.

1. Open the squelch completely. Paxon derives the DCD from the demodulator, not from the squelch.
2. Set the recording level so that **Last frame** shows -20 to -6 dB and **Recording level** »good«.

If **Frames damaged** grows strongly in relation to **Frames received**, the input is overdriven, the level is too low or the signal is
too weak.

## Transmit level and deviation {#transmit-level}

With FM the transmit level determines the deviation. Guide values are 3 to 3.5 kHz for AFSK at 1200 bit/s in 25 kHz channel spacing and
about 3 kHz at 9600 bit/s; correspondingly less in 12.5 kHz spacing. Too much deviation leads to limiting in the modulator and distortion
at the remote station.

Without a means of measuring, start with **Transmit level** 50 and reduce it until the remote station only just acknowledges without
errors, then go slightly above that. With SSB on HF the ALC must not respond.

Compressor, noise reduction and sound enhancements in the radio and the operating system have to be switched off.

## Level of the two tones {#emphasis}

At 1200 bit/s through the microphone socket the filter of some radios attenuates the 2200 Hz tone more than the 1200 Hz tone. Paxon makes
up for this itself when receiving; older modems such as those with the TCM3105 decode such signals poorly. **2200 Hz boost** counteracts it
when transmitting, by -12 to 12 dB; a negative value attenuates 2200 Hz. The louder of the two tones keeps the **Transmit level**, the
other one becomes quieter.

1. Send `Mark` (1200 Hz) and `Space` (2200 Hz) one after the other with **Calibrate** and compare the deviation.
2. Set **2200 Hz boost** so that it is about the same for both.
3. Then adjust the **Transmit level** again.

## Test signals {#test-signals}

**Calibrate** in the list of devices sends the chosen signal for a minute or until **Stop**:

- 300 and 1200 bit/s: `Mark`, `Space` or the change between both,
- 9600 bit/s: alternating tones or a bit error test. The bit errors are counted by a remote station with Paxon NT on its page
  **Reception**.

## Other parameters {#settings}

| Setting | Meaning |
|---|---|
| **Error correction** | FEC of the frames sent. **none**: plain AX.25. `FX.25`: Reed-Solomon check bytes that older receivers ignore. `IL2P`: decodable by IL2P stations only, with or without CRC. All three are always received. |
| **Channel** | left or right channel of the sound card |
| **TXDELAY** | time from keying to the first frame in units of 10 ms; 30 is 300 ms |
| **Persistence**, **Slottime** | p-persistent channel access; slot time in units of 10 ms |

## Several soundmodems on one sound card {#shared}

*Two radios*
:   One on the left, one on the right **Channel**, each with a PTT of its own, `RTS` and `DTR` of the same serial port for example.

*1200 and 9600 bit/s on one radio*
:   Choose the same sound devices, channels and PTT for both. They then wait for each other; while one transmits, the other neither
    transmits nor receives.

## Troubleshooting {#trouble}

»Sound device … not found«
:   The interface is missing or has another name after being replugged. Select it again.

No receive level
:   Wrong input, or the operating system denies access to the microphone. The permission is under »Privacy & Security« on macOS and under
    »Privacy & security« on Windows.

The transmitter is not keyed
:   Check the kind of **PTT** and the port. On Linux, `CM108` requires write permission for `/dev/hidraw*`, a serial port the group
    [`dialout`](page:devices#serial-ports).

The transmitter is keyed, the remote station does not answer
:   Mostly the deviation is too high or the TXDELAY too short. Reduce the **Transmit level** and raise the **TXDELAY**.
