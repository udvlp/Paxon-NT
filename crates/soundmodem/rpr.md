# Robust Packet: measurements

How many packets are lost by signal to noise ratio, before and after the iterative decoder
(`src/rpr/iterate.rs`), and when the fast speed is recommended. Measured on 2026-12-31, what
came after 4.0.4072 on 2027-01-01.

## Conditions

- UI frames with 150 bytes of text between two stations: 168 bytes before the coding, 7.2 s on the
  air with R300 and 2.7 s with R600. 1000 packets per value: the statistical uncertainty (95 %) is
  3 percentage points at 50 % and 0.6 at 1 %.
- The signal to noise ratio is the mean power (RMS) of the signal, not its peak power, to that of
  the noise in 3 kHz. A spectrum of signal and noise made at -9 dB gave -9.0 dB at 8 and at 48 kHz.
- *Noise*: white Gaussian noise. *Fading*: two ways of equal power 1 ms apart, each fading by itself
  (Rayleigh, spread 1 Hz: twice the deviation of a Gaussian spectrum), and the noise. That is none
  of the channels of ITU-R F.520, whose good one has 0.5 ms and 0.1 Hz, the moderate one 1 ms and
  0.5 Hz and the poor one 2 ms and 1 Hz. All tables are of this channel of our own but those that
  name the *poor channel*, which is that of F.520 ("The poor channel of ITU-R F.520").
- The receiver finds time and frequency by itself. It is off by a random 100 Hz at most.
- All of it is reckoned at a sample rate of 8 kHz, nothing was sent on the air.

The figures "after" are of 4.0.4071. For the program as it is the test `figures` makes them; they
are further down:

```
cargo test -p soundmodem --release -- --ignored --nocapture rpr::tests::figures
```

Those "before" are of 4.0.4070, which decodes the phase steps once with a Viterbi decoder, by a
program of its own with the same conditions (with fading without being off the frequency).

## Packets lost in noise

| SNR in dB | R300 before | R300 after | R600 before | R600 after |
|---|---|---|---|---|
| -10.0 | | 98.9 % | | |
| -9.5 | | 67.8 % | | |
| -9.0 | | 18.5 % | | |
| -8.5 | | 4.5 % | | |
| -8.0 | 100 % | 1.1 % | | |
| -7.5 | 96.3 % | 0.0 % | | |
| -7.0 | 61.2 % | 0.0 % | | |
| -6.5 | 18.5 % | 0.0 % | | |
| -6.0 | 3.5 % | 0.0 % | | |
| -5.0 | | | | 100 % |
| -4.5 | | | | 91.8 % |
| -4.0 | | | | 37.4 % |
| -3.5 | | | | 3.1 % |
| -3.0 | | | 100 % | 0.0 % |
| -2.5 | | | 98.8 % | 0.0 % |
| -2.0 | | | 84.0 % | 0.0 % |
| -1.5 | | | 41.3 % | 0.0 % |
| -1.0 | | | 14.6 % | 0.0 % |
| -0.5 | | | 2.5 % | 0.0 % |
| 0.0 | | | 0.8 % | 0.0 % |
| 0.5 | | | 0.1 % | 0.0 % |

Half of the packets come through 2.5 dB earlier at both speeds: R300 at -9.3 instead of -6.9 dB,
R600 at -4.1 instead of -1.6 dB. Per bit of the packets that is an Eb/N0 of 2.4 and 2.9 dB.

## Packets lost with fading

| SNR in dB | R300 before | R300 after | R600 before | R600 after |
|---|---|---|---|---|
| -9 | | 95.3 % | | |
| -6 | 94.5 % | 36.4 % | | |
| -3 | 27.8 % | 8.1 % | | 93.9 % |
| 0 | 1.8 % | 1.2 % | 90.0 % | 72.3 % |
| 3 | 0.2 % | 0.1 % | 55.8 % | 38.4 % |
| 6 | 0.0 % | 0.1 % | 17.2 % | 12.5 % |
| 9 | | | 1.8 % | 1.8 % |
| 12 | | | 0.1 % | 0.1 % |

## Peak power: the transmitter cuts harder

The tables above are of the transmitter of 4.0.4071 and refer to the mean power. A transmitter is
limited by its peak power (PEP), so what counts on the air is the SNR at the peak power: that above
plus the crest factor, the highest power of the envelope of the complex baseband to its mean one.
The transmitter cuts the peaks of the envelope and filters what that adds beside the signal, in
turns. After 4.0.4071 it went from 3 turns at 1.75 times the RMS level (filter 290 Hz, 121 taps)
to 8 at 1.25 times (265 Hz, 181 taps; then `CUT`, `CUTS` and `CUT_FILTER` in
`src/rpr/transmit.rs`). This part is of that transmitter, the one of 4.0.4072; how it cuts now
is in "The transmitter spares the symbols":

| | not cut | 4.0.4071 | 4.0.4072 |
|---|---|---|---|
| Crest factor, R300 / R600 | 9.5 / 8.7 dB | 5.8 / 5.9 dB | 3.9 / 4.0 dB |
| Half of the R300 packets lost, SNR at the mean power | -9.3 dB | -9.3 dB | -9.1 dB |
| Half of the R300 packets lost, SNR at the peak power | 0.2 dB | -3.5 dB | -5.2 dB |
| Half of the R600 packets lost, SNR at the mean power | -4.2 dB | -4.1 dB | -3.6 dB |
| Half of the R600 packets lost, SNR at the peak power | 4.5 dB | 1.7 dB | 0.4 dB |

- The best level is flat: 1.1 gives this receiver another 0.2 dB, 0.85 costs R600 something. Most of
  the gain comes from the lower level, about 0.3 dB of it from 8 turns instead of 3.
- A receiver that decodes in one pass, as that of 4.0.4070, loses more by the distortion: 0.4 dB
  with R300 and 0.7 dB with R600. At the same peak power it still gains 1.5 and 1.2 dB. That is why the
  level was not lower. Other programs and modems have not been tried.
- To filter only what is cut off, and not the signal, comes to the same within 0.2 dB.
- The mean power is about 2 dB higher at the same level.

Packets lost with the transmitter and the receiver of 4.0.4072 (test `figures` then), SNR at the
mean power; 200 packets per value with 540 bytes, about the most in a packet of a connection with
R600:

| Noise, SNR in dB | -9.5 | -9.0 | -8.5 | -8.0 | -7.5 | -7.0 |
|---|---|---|---|---|---|---|
| R300, 150 bytes | 88.0 % | 37.9 % | 9.3 % | 2.7 % | 0.7 % | 0.0 % |
| R300, 540 bytes | 98.0 % | 26.0 % | 11.5 % | 2.0 % | 1.0 % | |

| Noise, SNR in dB | -4.5 | -4.0 | -3.5 | -3.0 | -2.5 | -2.0 |
|---|---|---|---|---|---|---|
| R600, 150 bytes | 99.8 % | 91.0 % | 39.7 % | 3.6 % | 0.7 % | 0.0 % |
| R600, 540 bytes | | 100 % | 53.5 % | 3.5 % | 0.0 % | 0.0 % |

| Fading, SNR in dB | -9 | -6 | -3 | 0 | 3 | 6 | 9 | 12 |
|---|---|---|---|---|---|---|---|---|
| R300, 150 bytes | 97.6 % | 44.4 % | 11.1 % | 1.4 % | 0.3 % | 0.2 % | | |
| R600, 150 bytes | | | 95.8 % | 77.3 % | 44.9 % | 18.0 % | 3.0 % | 0.3 % |

## Time and frequency from the symbols

After 4.0.4072, measured on 2027-01-01. Told the time and the frequency of each packet and the
words of its header, the decoder of 4.0.4072 read half of the R300 packets at about -9.55 dB and
half of the R600 packets at -3.8 dB, where the receiver by itself came to -9.1 and -3.6 dB: 0.45
and 0.2 dB were lost before the decoder began, and another 0.1 dB in it (below, the drift of the
phase). The search for the preamble looks at phase steps, which have the noise of two symbols; it
found the time to 2 to 4 samples of the 24 of a symbol (2 samples off cost 0.3 dB, 3 cost 0.6 dB)
and the frequency to half a hertz, and the frequency then followed the steps of the data with
their noise. What changed:

- **Preamble and header as symbols that are known.** What the search finds is looked at again.
  Without their bits the nine symbols of the preamble are the same on each carrier, so they add
  up: that gives the frequency, the time (from how the filter's output changes with it) and how
  much of the power is a signal. With the header's symbols, whose word is found the same way,
  the frequency is right to 0.1 Hz and the time to a sample or two. Noise adds up far less than a
  signal, so the search may pass on more (`PREAMBLE_FIT` 0.30 instead of 0.38), and what comes
  after it turns noise away (`PREAMBLE_PART`, `HEADER_PART`).
- **One frequency for the decoder.** The symbols for the iterative decoder refer to the frequency
  found with the header. The decoder takes what is left from all symbols of the packet, and how
  it changes through the packet with a transmitter that drifts (`straightened` in
  `src/rpr/iterate.rs`).
- **The drift of the phase by the packet.** The decoder let the phase drift with a fixed
  probability of 0.07 per symbol: too much in noise, too little with fading. In noise 0.01 reads
  the packets that 0.07 reads 0.1 to 0.2 dB later, with fading 0.15 to 0.25 loses a seventh to a
  quarter fewer than 0.07. Now the decoder tries six values in each of its first four passes and
  takes the one with which the symbols are the most likely (`DRIFTS`).
- **The time follows the data.** The clock of the other station's sound card is not this one's:
  at 100 ppm a packet of 22 s is 2.6 samples off at its end. The symbols of the data tell the
  time too, though only a quarter of what it is off shows (the pulses are narrow in frequency:
  roll-off 0.2), so it is averaged over 100 symbols (`TIMING_OVER`).
- **What the first decoder reads is confirmed** (below, "Wrong packets and noise").

The packets lost with this receiver, and in brackets by that of 4.0.4072 on the same packets and
noise (test `bench::lost`, with `receive.rs` and `iterate.rs` of 4.0.4072 for the figures in
brackets). Both with the transmitter of 4.0.4072, so that the receivers alone differ; the
transmitter as it is now comes in the next part. None of these packets was used to choose a
value. The frequency is off by 100 Hz at most unless said otherwise:

| Noise, SNR in dB | -10.0 | -9.5 | -9.0 | -8.5 | -8.0 |
|---|---|---|---|---|---|
| R300, 150 bytes, 1000 packets | 94.1 % (99.7) | 30.3 % (85.9) | 1.4 % (36.7) | 0.1 % (9.4) | 0.1 % (2.9) |
| R300, 540 bytes, 300 packets | 99.3 % (100) | 21.7 % (96.7) | 1.3 % (29.0) | 1.0 % (7.3) | 0.0 % (1.7) |

| Noise, SNR in dB | -4.5 | -4.0 | -3.5 | -3.0 | -2.5 |
|---|---|---|---|---|---|
| R600, 150 bytes, 1000 packets | 97.2 % (100) | 60.4 % (90.2) | 6.7 % (39.4) | 0.1 % (5.1) | 0.0 % (0.7) |
| R600, 540 bytes, 300 packets | 100 % (100) | 81.0 % (100) | 0.3 % (51.3) | 0.0 % (4.7) | 0.0 % (0.0) |

| Fading, SNR in dB | -9 | -6 | -3 | 0 | 3 | 6 | 9 | 12 |
|---|---|---|---|---|---|---|---|---|
| R300, 150 bytes, 2000 packets | 92.8 % (97.0) | 25.5 % (47.0) | 5.2 % (11.9) | 1.3 % (2.3) | 0.2 % (0.4) | | | |
| R600, 150 bytes, 2000 packets | | | | 71.6 % (77.2) | 40.1 % (48.2) | 14.3 % (17.3) | 3.0 % (3.0) | 0.2 % (0.2) |

Half of the packets come through 0.5 dB earlier with R300 (-9.65 instead of -9.15 dB) and 0.3 dB
earlier with R600 (-3.9 instead of -3.6 dB), nine of ten 0.65 and 0.45 dB earlier. With fading
R300 loses half as many packets from -6 to 0 dB, which 4.0.4072 does with a signal 1.3 dB
stronger; R600 loses a sixth fewer from 0 to 6 dB (0.5 dB).

| Other conditions | SNR in dB | 4.0.4072 | now |
|---|---|---|---|
| R300, 150 bytes, off by 180 Hz at most, 600 packets | -9.5 / -9.0 | 88.7 % / 40.5 % | 29.8 % / 0.8 % |
| R600, 150 bytes, off by 180 Hz at most, 600 packets | -3.5 | 36.5 % | 5.0 % |
| R300 / R600, 150 bytes, fading, off by 180 Hz at most, 600 packets | -3 / 6 | 11.8 % / 17.3 % | 5.3 % / 14.8 % |
| R300, 540 bytes, clock 100 ppm fast, 300 packets | -9.5 / -9.0 | 97.7 % / 39.3 % | 26.3 % / 1.3 % |
| R300, 540 bytes, clock 100 ppm slow, 300 packets | -9.5 / -9.0 | 99.7 % / 44.3 % | 20.0 % / 0.7 % |
| R600, 540 bytes, clock 100 ppm fast / slow, 300 packets | -3.5 | 51.7 % / 61.7 % | 3.0 % / 1.0 % |
| R300, 150 bytes, frequency drifting by 0.05 Hz/s, 300 packets | -9.5 / -9.0 | 89.3 % / 39.7 % | 29.7 % / 1.3 % |
| R300, 150 bytes, frequency drifting by 0.2 Hz/s, 300 packets | -9.5 / -9.0 | 93.3 % / 57.3 % | 57.0 % / 4.3 % |
| R600, 150 bytes, frequency drifting by 0.05 / 0.2 Hz/s, 300 packets | -3.5 | 43.0 % / 53.7 % | 8.7 % / 26.7 % |
| R300, 540 bytes, frequency drifting by 0.05 Hz/s, 200 packets | -9.5 / -9.0 | 96.5 % / 44.5 % | 26.5 % / 1.0 % |
| R600, 540 bytes, frequency drifting by 0.05 Hz/s, 200 packets | -3.5 | 60.0 % | 3.0 % |

Three packets one right after another in a transmission, 300 transmissions per value (900
packets); the packets lost:

| | R300, noise -9.5 / -9.0 / -8.0 / 10 dB | R600, noise -3.5 / -3.0 / 10 dB | R300, fading 0 dB | R600, fading 9 dB |
|---|---|---|---|---|
| 4.0.4072 | 87.9 % / 40.0 % / 1.9 % / 0.0 % | 39.3 % / 5.1 % / 0.0 % | 2.2 % | 3.1 % |
| now | 29.8 % / 1.1 % / 0.0 % / 0.0 % | 6.4 % / 0.2 % / 0.0 % | 1.3 % | 3.9 % |

Two stations at once: while a packet goes on, another station begins one at a frequency of its
own (both within 100 Hz of the middle). 400 pairs per value; the SNR is that of the first packet,
lost are the first packet / the other one:

| The other one is | Speed, SNR in dB | 4.0.4072 | now |
|---|---|---|---|
| 10 dB weaker | R300, 0 | 0.0 % / 100 % | 0.0 % / 100 % |
| 10 dB weaker | R300, 10 | 0.0 % / 97.0 % | 0.0 % / 97.0 % |
| 10 dB weaker | R600, 5 | 0.0 % / 100 % | 0.0 % / 100 % |
| 10 dB weaker | R600, 10 | 0.0 % / 87.8 % | 0.0 % / 90.0 % |
| as strong | R300, 5 | 4.0 % / 91.5 % | 0.5 % / 93.8 % |
| as strong | R600, 8 | 70.2 % / 72.0 % | 70.8 % / 68.2 % |
| 10 dB stronger | R300, -5 | 95.5 % / 0.0 % | 94.8 % / 0.0 % |
| 10 dB stronger | R600, 0 | 93.2 % / 0.0 % | 93.2 % / 0.0 % |

Other transmitters: one that does not cut its peaks at all, and that of 4.0.4071 (3 turns at 1.75
times the RMS level). 150 bytes, 600 packets per value, SNR at the mean power; in brackets the
receiver of 4.0.4072:

| SNR in dB | R300, noise -10.0 / -9.5 / -9.0 | R600, noise -4.5 / -4.0 / -3.5 | R300, fading -3 | R600, fading 6 |
|---|---|---|---|---|
| not cut | 72.5 % / 5.8 % / 0.7 % (98.5 / 67.7 / 21.3) | 73.3 % / 7.2 % / 0.0 % (96.3 / 41.3 / 2.3) | 4.2 % (9.2) | 10.2 % (11.3) |
| 4.0.4071 | 67.2 % / 4.0 % / 0.5 % (98.0 / 63.7 / 18.0) | 66.8 % / 5.3 % / 0.0 % (93.7 / 34.7 / 1.7) | 4.2 % (8.5) | 10.0 % (9.8) |

The test `figures` makes these tables for the program as it is: this receiver with the
transmitter as it is now ("The transmitter spares the symbols"), in brackets with the
transmitter of 4.0.4072 on the same packets. 1000 packets per value with 150 bytes, 200 with
540; the SNR is that of the mean power, of which the transmitter has 0.43 dB (R300) and 0.36 dB
(R600) more now at the same peak power (crest factor by this test, the mean of 40 packets: 3.5
and 3.6 dB, before 3.9 and 4.0 dB):

| Noise, SNR in dB | -10.0 | -9.5 | -9.0 | -8.5 | -8.0 | -7.5 |
|---|---|---|---|---|---|---|
| R300, 150 bytes | 98.9 % (95.1) | 54.6 % (30.8) | 3.8 % (1.2) | 0.3 % (0.1) | 0.2 % (0.0) | 0.0 % (0.0) |
| R300, 540 bytes | | 62.0 % (22.5) | 0.5 % (0.5) | 0.5 % (0.0) | 0.0 % (0.0) | 0.5 % (0.0) |

| Noise, SNR in dB | -5.0 | -4.5 | -4.0 | -3.5 | -3.0 | -2.5 |
|---|---|---|---|---|---|---|
| R600, 150 bytes | 100 % (100) | 99.3 % (98.5) | 68.4 % (59.9) | 8.2 % (5.6) | 0.1 % (0.0) | 0.0 % (0.0) |
| R600, 540 bytes | | | 89.5 % (82.0) | 2.5 % (0.5) | 0.0 % (0.0) | 0.0 % (0.0) |

| Fading, SNR in dB | -9 | -6 | -3 | 0 | 3 | 6 | 9 | 12 |
|---|---|---|---|---|---|---|---|---|
| R300, 150 bytes | 94.5 % (93.8) | 26.2 % (23.1) | 5.4 % (4.8) | 1.0 % (0.9) | 0.0 % (0.0) | 0.1 % (0.1) | | |
| R600, 150 bytes | | | 94.4 % (94.0) | 72.3 % (72.0) | 37.1 % (37.3) | 15.8 % (14.8) | 3.2 % (3.1) | 0.2 % (0.3) |

After packets with R600 in noise at -1.5, -1 and -0.5 dB the test has R600 recommended by 17,
78 and 99 % of them, as with the transmitter of 4.0.4072.

What is left, by the trials with time, frequency and header told (with the decoder of 4.0.4072
and other packets, 400 to 600 per value):

- In noise, finding the packet and its time and frequency loses nothing any more: told all
  that, and with the phase drifting by 0.01, that decoder lost 28 % of the R300 packets at
  -9.5 dB and 6 % of the R600 packets at -3.5 dB, which is what the receiver loses by itself
  now. What is left is in the decoder: 30 passes instead of 12 read 6 of 100 more there, less
  than 0.1 dB; what another way of decoding would bring (the phases of all carriers together,
  or more states for the phase) has not been tried.
- With fading at 0 dB R300 loses 1.3 % where it lost 0.3 % told all that: the preamble or the
  header was in a fade and is not found. R600 with fading gained nothing by being told: its
  limit is the decoder, which follows a phase that turns fast less well than it reads noise.
- A receiver that knew the channel itself has not been reckoned.

What did not pay and is not in the program:

- The drift of the phase by the level of each symbol (less with a strong one): no difference
  beyond that between two runs.
- The clock of the other station told to the decoder, which turned each carrier back by it:
  54.5 % lost instead of 55 %. The decoder follows such a turn by itself; what a clock costs is
  the time at which the symbols are taken.
- Lower limits for the search and what comes after it (0.25, 0.26 and 0.25 instead of 0.30,
  0.30 and 0.27): noise alone took the channel for busy 0.1 % of the time, and 2 % with 0.25,
  0.24 and 0.23.
- The header's word by what stays of the symbols alone: with a strong signal that fades, the
  phase has turned since the preamble, and R600 lost 0.7 % at 12 dB and 0.4 % at 15 dB instead
  of 0.2 % and 0.0 %. Now the steps decide when they leave no doubt (`STEPS_SURE`).
- A packet whose steps fit the preamble and the header as 4.0.4072 wanted it, taken besides:
  nothing more with fading, and noise alone took the channel for busy 1.2 % of the time.
- To take the first decoder's packet only when the iterative one reads the same by itself
  beyond doubt: R600 with fading at 9 dB lost 4.4 % instead of 2.4 %.

The time the receiver takes on a PC with nothing else running (one core of an Intel Core
i9-12900HK; a Raspberry Pi has not been tried):

| | 4.0.4072 | now |
|---|---|---|
| Noise alone, at 48 kHz | 305 to 311 times real time | 278 to 299 times |
| R300, 150 bytes (8.4 s with the noise around it): clean / at -9.0 dB / not read at -10.5 dB | 30 / 36 / 34 ms | 27 / 32 / 49 ms |
| R600, 150 bytes (3.9 s): clean / at -3.25 dB / not read at -5 dB | 11 / 19 / 26 ms | 13 / 20 / 33 ms |
| R300, 800 bytes of text (34 s): clean / at -9.2 dB / not read at -10.5 dB | 145 / 166 / 100 ms | 169 / 195 / 167 ms |
| R600, 800 bytes of text (12 s): clean / at -3.4 dB / not read at -5 dB | 48 / 90 / 85 ms | 41 / 74 / 82 ms |

A packet that is not read takes longer because it is found more often and then decoded in all
twelve passes, the first four of which try the drifts; while a signal is there, the search
passes on about 13 preambles a second, each of which is looked at over nine symbols.

## The transmitter spares the symbols

After 4.0.4072, measured on 2027-01-01. The transmitter of 4.0.4072 cut the peaks and filtered
the whole signal, eight times ("Peak power" above). At the same mean power its signal is read
later than one that is not cut: by 0.25 dB with R300 and 0.55 dB with R600 by the receiver as it
is now, by 0.5 and 0.9 dB by one that decodes in one pass (400 packets per value). That is what
the distortion costs, and why the level was not lower. What changed (`Cutting`, `CUT_FILTER`
and `BAND_FILTER` in `src/rpr/transmit.rs`):

- **Only what is cut off is filtered**, and its filter ends at the channel's edge (240 Hz from the
  middle, 361 taps). The filter of 4.0.4072 (265 Hz, 181 taps) let pass part of what lay between
  250 and 300 Hz from the middle; that made the cutting easier and is the -48 dB beside the
  channel in the table. The signal itself goes through a filter once, before the last four
  turns: its pulses are cut off at their ends, which without that filter leaves -56 to -69 dB
  per 50 Hz far beside the channel.
- **The symbols are spared.** The data are in the phase steps, so a symbol that comes out larger
  than it was does no harm, and one that comes out smaller or turned does. Each turn looks at
  what it would do to every symbol at its middle (with the filter of the pulses) and leaves out
  0.8 of the part that makes the symbol smaller than it was, or turns it. What is cut off goes
  the more into symbols that become larger and between the symbols, where a receiver with that
  filter does not look.
- **16 turns**, each taking three times what is above the level, as less of it arrives.

| 150 bytes, R300 / R600 | 4.0.4072 | now | now with the level at 1.4 |
|---|---|---|---|
| Crest factor (the highest peak of 30 packets) | 3.95 / 4.01 dB | 3.52 / 3.65 dB | 3.95 / 4.10 dB |
| The same behind a transmitter's filters | 4.03 / 4.09 dB | 3.61 / 3.73 dB | 4.07 / 4.20 dB |
| Mean power at the same peak power | 40 % of it | 44 % / 43 % | 40 % / 39 % |
| Symbols smaller than they were (RMS, in terms of their length) | 12.0 % / 10.0 % | 11.4 % / 9.3 % | 9.1 % / 7.4 % |
| Symbols turned | 7.3 % / 11.3 % | 6.5 % / 10.1 % | 5.0 % / 7.6 % |
| How regular the phase steps are (1: all alike) | 0.9941 / 0.9865 | 0.9954 / 0.9892 | 0.9973 / 0.9939 |
| In the 250 Hz beside the channel, to the power inside (the worse side) | -48 / -47 dB | -58 / -60 dB | -60 / -63 dB |
| Farther than 275 Hz from the middle, below and above (R300; test `level_and_band`) | -85.5 and -79.3 dB | -86.5 and -86.4 dB | |
| The same with R600 | -87.7 and -80.4 dB | -86.5 and -87.6 dB | |

"Behind a transmitter's filters" is after a high pass of the audio path (300 Hz, two poles) and a
sideband filter from 300 to 2700 Hz with 1 dB of ripple (Chebyshev, eight poles at each edge):
the peaks grow by 0.1 dB, as before. With 540 bytes the crest factor is 3.48 / 3.55 dB, with 20
bytes 3.63 / 3.86 dB (the preamble is a larger part). No sample is above the limit; the peaks
come to 0.99 of it (`room`). Per 50 Hz the signal is at -94 dB or less from 50 Hz beside the
channel on, but for the 150 Hz above 1805 Hz, where it has -83 to -87 dB, as the signal that is
not cut has.

So the same level, 1.25, makes a signal that is as regular as before and has 0.4 dB more mean
power at the same peak power. The packets lost at the same peak power with three receivers: this
one, that of 4.0.4072, and that of 4.0.4072 without its iterative decoder, which stands for
receivers that decode in one pass (WinRPR and the modems of SCS have not been tried). The SNR is
that of the peak power, on packets that were not used to choose a value (test `bench::lost` with
`RPR_PEP=1`; 1000 packets per value in noise, 300 with 540 bytes; "level 1.4" is
`RPR_TX=level=1.4`, whose packets were counted before the signal itself got its filter, which
does not change the symbols; its figures above are with it):

| Noise: SNR at the peak power at which half / nine of ten come | Transmitter of 4.0.4072 | now | now with the level at 1.4 |
|---|---|---|---|
| R300, 150 bytes, this receiver | -5.74 / -5.34 dB | -6.06 / -5.69 dB | -5.74 / -5.31 dB |
| R300, 150 bytes, receiver of 4.0.4072 | -5.20 / -4.52 dB | -5.46 / -4.77 dB | -5.21 / -4.54 dB |
| R300, 150 bytes, one pass | -2.58 / -1.93 dB | -2.91 / -2.21 dB | -2.64 / -1.98 dB |
| R600, 150 bytes, this receiver | 0.02 / 0.43 dB | -0.18 / 0.09 dB | -0.04 / 0.33 dB |
| R600, 150 bytes, receiver of 4.0.4072 | 0.41 / 0.90 dB | 0.09 / 0.60 dB | 0.28 / 0.81 dB |
| R600, 150 bytes, one pass | 3.25 / 4.17 dB | 2.85 / 3.73 dB | 2.99 / 3.81 dB |
| R300, 540 bytes, this receiver | -5.72 / -5.41 dB | -6.10 / -5.85 dB | -5.73 / -5.42 dB |
| R300, 540 bytes, one pass | -2.26 / -1.61 dB | -2.58 / -1.91 dB | -2.34 / -1.75 dB |
| R600, 540 bytes, this receiver | -0.06 / 0.24 dB | -0.19 / -0.07 dB | -0.10 / 0.15 dB |
| R600, 540 bytes, one pass | 3.90 / 4.84 dB | 3.43 / 4.35 dB | 3.57 / 4.36 dB |

| Poor channel, packets lost (transmitter of 4.0.4072 → now) | SNR at the peak power | R300 | SNR at the peak power | R600 |
|---|---|---|---|---|
| 150 bytes, this receiver, 2000 packets | -2 / 1 / 4 dB | 17.3 / 3.1 / 0.6 % → 13.6 / 2.7 / 0.6 % | 7 / 10 / 13 dB | 42.0 / 15.2 / 3.1 % → 39.4 / 13.4 / 3.0 % |
| 150 bytes, receiver of 4.0.4072, 2000 packets | -2 / 1 / 4 dB | 38.9 / 8.1 / 1.2 % → 33.3 / 6.7 / 1.2 % | 7 / 10 / 13 dB | 52.9 / 19.9 / 3.3 % → 50.9 / 17.4 / 2.9 % |
| 150 bytes, one pass, 2000 packets | 1 / 4 / 7 dB | 35.0 / 1.3 / 0.2 % → 26.9 / 1.2 / 0.2 % | 10 / 13 / 16 dB | 29.6 / 5.7 / 0.8 % → 25.3 / 4.7 / 0.8 % |
| 540 bytes, this receiver, 400 packets | -2 / 1 dB | 16.2 / 3.2 % → 14.2 / 3.2 % | 7 / 10 dB | 83.0 / 42.0 % → 82.8 / 35.8 % |
| 540 bytes, receiver of 4.0.4072, 400 packets | -2 / 1 dB | 67.2 / 16.8 % → 59.5 / 13.0 % | 7 / 10 dB | 96.0 / 48.2 % → 94.2 / 41.2 % |
| 540 bytes, one pass, 400 packets | 1 / 4 dB | 54.5 / 1.2 % → 39.5 / 0.8 % | 10 / 13 dB | 54.8 / 7.5 % → 45.0 / 4.8 % |

- At the same peak power every receiver reads 0.2 to 0.5 dB weaker signals: this one 0.3 dB with
  R300 and 0.2 to 0.35 dB with R600, the one-pass receiver 0.3 and 0.45 dB. No wrong packet and
  none twice in the 80600 packets of these tables with the transmitter as it is.
- Nearly all of that is the mean power, which is 0.43 dB (R300) and 0.36 dB (R600) higher at the
  same peak power: 3.5 and 3.65 dB below it instead of 3.95 and 4.0 dB. A transmitter that is
  limited by its mean power and not by its peaks gains nothing: at the same mean power this
  receiver reads the signal 0.1 to 0.2 dB later with R300 and up to 0.15 dB later with R600 (the
  tables of the test `figures` above). What the sparing itself brings shows at the level 1.4,
  which has the mean power of before: 0.3 dB with R600 for the one-pass receiver (0.45 dB with
  540 bytes), 0.05 to 0.1 dB with R600 for the others, nothing with R300. Without the sparing a
  lower level cost the one-pass receiver with R600 (level 1.1, cut as 4.0.4072 did: -0.06 dB at
  half and -0.19 dB at nine of ten, where this receiver gained 0.25 and 0.15 dB); with it the
  level 1.15 brings the one-pass receiver as much as 1.25 and this receiver another 0.1 dB, for
  0.25 dB more mean power and -46 dB beside the channel: not taken.
- The sparing counts on a receiver that takes the symbols with a filter like that of the
  pulses. A one-pass receiver with a roll-off of 0.4 instead of 0.2 still gains 0.3 / 0.2 dB
  (R300, half / nine of ten) and 0.35 / 0.3 dB (R600), one whose filter is 2.5 symbols long
  instead of 10 gains 0.2 and 0.25 dB (600 packets per value). One that takes 1/60 s of the
  samples as they are (in which the carriers do not disturb each other either) loses 0.1 dB with
  R300, and 0.2 dB with the level at 1.4; it reads R300 2.3 dB later than the others anyway and
  R600 not at all below 6.5 dB. How the modems of SCS and WinRPR take the symbols is not known
  here.
- To make a packet takes as long as before: 22 ms with R300 and 8 ms with R600 for 150 bytes
  (4.0.4072: 27 and 10 ms), 104 and 39 ms for 800 bytes of text, 34 s on the air with R300 (110
  and 38 ms). Only the samples above the level go through the filter now, which pays for the
  turns being twice as many. (One core of an Intel Core i9-12900HK, the least of three runs
  while other programs used the processor; a Raspberry Pi has not been tried.)

What did not pay and is not in the program:

- To give back to the signal after each turn what the turn took from the symbols, instead of not
  taking it: the peaks come up again every time, the crest factor was 4.8 to 5.2 dB.
- A wider filter for what is cut off: with what lay between 250 and 300 Hz the crest factor was
  0.15 dB lower at the same distortion, and the signal -33 dB beside the channel.
- To spare more than 0.8: with 0.9 the crest factor is 0.3 dB higher, with all of it the turns
  do not come to an end. To spare only what makes a symbol smaller turns the symbols (15 and
  22 %), to spare only what turns them makes them smaller (34 and 28 %).
- More than 16 turns bring nothing, 12 turns that take four times what is above the level come to
  the same, 8 leave the peaks 5 % higher.
- A symbol counted as smaller only below 0.85 or 0.93 of what it was: the crest factor is 0.4
  and 0.2 dB higher at the same level, which is the same as a higher level.
- The phases with which the carriers begin are left as they are: a receiver may look for the
  preamble of all carriers at once, and then it depends on them.

## The poor channel of ITU-R F.520

The fading of the other tables, two ways 1 ms apart with a spread of 1 Hz each, is none of the
channels of ITU-R F.520. Its *poor* channel has two ways of equal power 2 ms apart, each fading
by itself with a spread of 1 Hz (twice the deviation of a Gaussian spectrum); the test
`bench::lost` takes the delay and the spread as `RPR_DELAY` and `RPR_SPREAD`. Packets lost there
with receiver and transmitter as they are now, and in brackets with those of 4.0.4072 on the same
packets, ways and noise. 150 bytes, 2000 packets per value, the frequency off by 100 Hz at most,
SNR at the mean power:

| Poor channel, SNR in dB | -6 | -3 | 0 | 3 | 6 | 9 | 12 | 15 |
|---|---|---|---|---|---|---|---|---|
| R300, 150 bytes | 19.7 % (39.6) | 3.6 % (8.4) | 1.0 % (1.4) | 0.2 % (0.2) | 0.0 % (0.0) | | | |
| R600, 150 bytes | | | | 42.8 % (53.6) | 15.4 % (19.2) | 2.8 % (2.8) | 0.2 % (0.2) | 0.0 % (0.0) |

- That is the receiver's gain: with the transmitter of 4.0.4072 this receiver lost 17.0, 3.1,
  1.0, 0.2 and 0.0 % (R300) and 41.3, 14.9, 2.7, 0.2 and 0.0 % (R600) of the same packets. At
  the same mean power the transmitter as it is now brings nothing, as in noise; at the same peak
  power its signal is 0.43 dB (R300) and 0.36 dB (R600) stronger, and the table of "The
  transmitter spares the symbols" has what that brings in this channel.
- A one-pass receiver (that of 4.0.4072 without its iterative decoder) and the transmitter of
  4.0.4072 lost 99.0, 36.1, 1.8, 0.2 and 0.0 % (R300) and 78.1, 30.4, 4.5, 0.5 and 0.1 % (R600).
- R300 has it a little easier here than in the channel of the other tables, and R600 the same:
  there this receiver lost 25.5 and 5.2 % at -6 and -3 dB with R300 and 40.1 and 14.3 % at 3 and
  6 dB with R600 (transmitter of 4.0.4072). Ways 2 ms apart fade at different times on the eight
  carriers more often than ways 1 ms apart, and the code reaches over all of them.
- Long packets of R600 fare badly in it with any receiver: with 540 bytes 83 % are lost at 7 dB
  and 36 % at 10 dB of the peak power (4.0.4072: 96 % and 48 %), where R300 with 540 bytes loses
  14 % at -2 dB and 3 % at 1 dB (4.0.4072: 60 % and 13 % with the transmitter as it is now, 67 %
  and 17 % with its own; 400 packets per value, table of the transmitter).
- No wrong packet and none twice in these 20000 packets.

## Long packets

The receiver gives up a packet whose steps look like noise (`LOST` in `src/rpr/receive.rs`). In
4.0.4071 the limits, 0.67 for R300 and 0.912 for R600, were too near to weak signals: the longer the
packet, the sooner its average falls below once. With the transmitter of 4.0.4072 and 540 bytes,
R600 lost 66 % at -2.5 dB and 29 % at -2 dB, now none. With 0.65 and 0.90 as many packets come as
without the rule.

## R600 recommended

Every packet recommends to the other station the speed for its answers, by how regular the phase
steps were (`FAST` in `src/rpr/receive.rs`). With the iterative decoder the limit went from 0.925 to
0.895:

| Channel | SNR in dB | 4.0.4070 | 4.0.4071 | 4.0.4072 |
|---|---|---|---|---|
| Noise | -2 | 0 % | 11 % | 0 % |
| Noise | -1.5 | 0 % | 96 % | 12 % |
| Noise | -1 | 0 % | 99 % | 88 % |
| Noise | 0 | 95 % | 100 % | 100 % |
| Fading | 0 | 3 % | 32 % | 17 % |
| Fading | 3 | 72 % | 97 % | 93 % |
| Fading | 6 | 100 % | 100 % | 100 % |

(After packets with R300, 200 to 400 per value.) 4.0.4072 has the same limit as 4.0.4071: the
harder cutting makes the steps less regular, and R600 needs 0.5 dB more. A lower limit would
follow the whole gain in noise, but recommend R600 more often with fading at 0 dB, where three quarters of its packets are
lost, and sooner to other transmitters as well.

With the time and the frequency taken from the symbols the steps are a little more regular. On
the same 400 packets per value R600 is recommended in noise at -2, -1.5, -1 and 0 dB after 0, 22,
99 and 100 % of the packets (4.0.4072: 0, 13, 90 and 100 %), and with fading at 0, 3 and 6 dB
after 17, 96 and 100 % (14, 92 and 100 %). The limit stays.

With the transmitter that spares the symbols, and the SNR at the mean power as in all of this
part, it is 0, 12, 97 and 100 % in noise and 15, 95 and 100 % with fading on the same 400 packets
per value: the same within what 400 packets tell, but for -1.5 dB (12 % instead of 22 %). At the
same peak power that transmitter's signal is 0.4 dB stronger, so that R600 is recommended about
0.3 dB earlier there. The limit stays, and R600 is recommended from about -1 dB of the mean
power, as before.

## Wrong packets and noise

- An FCS of 16 bits fits wrong bytes once in 65536 times, and the iterative decoder asks it in every
  pass. In trials that believed it at once, 2 wrong packets came out of some ten thousand. So a
  packet is taken only when the decoder expects less than half a wrong bit in it, or reads it twice.
- The first decoder, that of the steps, has the FCS alone, and it fails most of the time with a
  weak signal, so that one wrong packet in 65536 is to be expected there, with 4.0.4072 as well
  (which gave none in 24000 packets). With the receiver as it is now but for what follows, one
  wrong frame came out of 12000 R300 packets at -8 dB. So what the first decoder reads is taken
  at once only when the steps are as regular as they are where it does not err (`TRUSTED` in
  `src/rpr/receive.rs`); else the iterative decoder must read the same packet in one of its
  passes, or another one beyond doubt. On the same 12000 packets no wrong frame comes any
  more, and none came in 112000 others (R300 at -8.5 dB and R600 at
  -3 dB in noise, 32000 each; with fading at -3 and 6 dB, 24000 each), nor in the 66000 of the
  tables above; no frame came twice. With the transmitter that spares the symbols: none wrong
  and none twice in 48800 packets with this receiver (the tables of that part, of the poor
  channel and of the recommendation). The receiver of 4.0.4072 gave one wrong frame in the
  trials of the transmitter (an R300 packet at -4 dB of the peak power).
- In 100 hours of noise alone there was no frame. The channel was taken for busy for 50 s in all,
  0.014 % of the time, and 9 times a packet seemed to begin and was given up as damaged. With
  4.0.4072 and the same noise: no frame, busy for 4064 s (1.1 %), 794 packets given up (test
  `bench::noise_alone`).
- The time the receiver takes is in the table of "Time and frequency from the symbols". In
  4.0.4071 a packet that is not read took 1.5 s, as the processor came to numbers with which it
  reckons slowly. A Raspberry Pi has not been tried.
