Paxon can transmit and receive with the sound card, without a TNC and without another program. It makes the tones itself and
evaluates what the radio hears.

## What you need {#needs}

A radio and a connection to the computer that carries sound both ways and switches the transmitter on:

- *Radio with a built-in USB sound card*: a USB cable, nothing else.
- *Any other*: an interface with a USB sound card of its own, Digirig or SignaLink USB for example, and the cable for your
  radio.

For 1200 bit/s the jacks for speaker and microphone are enough. For 9600 bit/s the radio needs a data jack that is made for
it.

![Sound both ways, and the line that switches the transmitter on](drawing:sound-card)

## Suitable devices {#hardware}

| Device | **PTT** |
|---|---|
| Icom IC-705, IC-7300, IC-9700 | `CI-V` on the USB cable, nothing else |
| Yaesu FT-991A, Kenwood TS-590SG and others with a USB sound card | `RTS` or `DTR`, as set in the menu of the radio |
| SignaLink USB | **none**, it switches itself |
| Digirig Mobile | `RTS` |
| AIOC, the cable for handhelds by Baofeng, Quansheng and the like | `CM108` |
| DRA series and RA-35 by Masters Communications | `CM108` |

Digirig, SignaLink and DRA come with cables for nearly every radio with a data jack. These are examples from what the makers say;
not every one of them has been tried with Paxon NT.

## Setting it up in Paxon {#setup}

1. Connect the interface and switch the radio on.
2. Choose **Tools › Settings › Devices**, click **Add** and choose `Soundmodem`.
3. Under **Input (recording)** and **Output (playback)**, choose the sound card of the interface. Do not leave the normal sound
   card there, or you will transmit the sounds of your system.
4. Choose the **Mode** of your digipeater, nearly always 1200 Bd AFSK.
5. Under **PTT**, choose how the transmitter is switched on, see the next table.
6. Click **OK** and then **Apply**.

![The properties of the soundmodem](scene:soundmodem)

## Switching the transmitter on {#ptt}

| **PTT** | For |
|---|---|
| **none** | interfaces that notice by the sound itself that you transmit (VOX), SignaLink USB for example |
| `RTS`, `DTR` | interfaces with a serial port, Digirig for example; choose it under **PTT port** |
| `CM108` | interfaces with a USB sound chip that switches the transmitter itself; **GPIO** 3 is mostly right |
| `CI-V` | Icom radios over their USB cable; address and baud rate as set in the radio |

CI-V has not been tried with a real radio yet.

## Setting the receive level {#receive-level}

Most depends on this. Open the properties once more, page **Reception**:

![The reception is set well](scene:soundmodem-reception)

1. Open the squelch of the radio all the way.
2. Wait until a station transmits. **Last frame** then shows its callsign and its level.
3. Set the recording level in the operating system or on the interface so that it says -20 to -6 dB there, and »good« at
   **Recording level**.

If **Frames damaged** rises faster than **Frames received**, the level is wrong or the signal is too weak.

## Setting the transmit level {#transmit-level}

Too loud is worse than too low: nobody understands a distorted signal. Start with **Transmit level** 50 and turn the volume of
the sound card down as far as the digipeater still answers reliably. Best have a friend listen with a second radio.

Switch off all sound enhancements of the operating system and the radio, compressor and noise reduction too.

## Setting it with a test signal {#test-signals}

If you can measure the deviation, select the soundmodem under **Tools › Settings › Devices** and click **Calibrate**. It
sends the signal you choose for a minute, with **Stop** for less:

- `Mark`, `Space` or the change between both at 300 and 1200 bit/s,
- alternating tones or a bit error test at 9600 bit/s. The bit errors are counted by another station with Paxon NT on its
  page **Reception**.

## The other settings {#settings}

| Setting | Meaning |
|---|---|
| **Error correction** | **none** is right everywhere. `FX.25` helps with weak signals and does not disturb others; `IL2P` is understood only by stations that use it too. All of them are always received. |
| **Channel** | left or right if two radios are on the sound card |
| **TXDELAY** | the time until your transmitter really transmits: 30 is 300 milliseconds. Better try smaller values only when everything works. |
| **Persistence**, **Slottime** | how politely Paxon waits for a free frequency; leave them |

## It does not work? {#trouble}

»Sound device … not found«
:   The interface is not plugged in or has another name after moving it. Choose it again.

The level stays at the very bottom
:   Wrong input, or the operating system does not allow Paxon the microphone. On the Mac that is in the system settings under
    »Privacy & Security«, on Windows under »Privacy & security«.

I hear others, but my transmitter does not come on
:   The PTT is wrong. On Linux, `CM108` needs the right to write to `/dev/hidraw*`, and serial ports the group
    [`dialout`](page:devices#serial-ports).

My transmitter comes on, but nobody answers
:   Mostly the sound is too loud. Turn it down clearly and try again.
