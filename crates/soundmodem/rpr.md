# Robust Packet: measurements

How many packets are lost by signal to noise ratio, before and after the iterative decoder
(`src/rpr/iterate.rs`), and when the fast speed is recommended. Measured on 2026-12-31.

## Conditions

- UI frames with 150 bytes of text between two stations: 168 bytes before the coding, 7.2 s on the
  air with R300 and 2.7 s with R600. 1000 packets per value: the statistical uncertainty (95 %) is
  3 percentage points at 50 % and 0.6 at 1 %.
- The signal to noise ratio is the mean power (RMS) of the signal, not its peak power, to that of
  the noise in 3 kHz. A spectrum of signal and noise made at -9 dB gave -9.0 dB at 8 and at 48 kHz.
- *Noise*: white Gaussian noise. *Fading*: two ways of equal power 1 ms apart, each fading by itself
  (Rayleigh, spread 1 Hz), and the noise.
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
turns (`CUT`, `CUTS`, `CUT_FILTER` in `src/rpr/transmit.rs`). After 4.0.4071 it went from 3 turns at
1.75 times the RMS level (filter 290 Hz, 121 taps) to 8 at 1.25 times (265 Hz, 181 taps):

| | not cut | 4.0.4071 | now |
|---|---|---|---|
| Crest factor, R300 / R600 | 9.5 / 8.7 dB | 5.8 / 5.9 dB | 3.9 / 4.0 dB |
| Half of the R300 packets lost, SNR at the mean power | -9.3 dB | -9.3 dB | -9.1 dB |
| Half of the R300 packets lost, SNR at the peak power | 0.2 dB | -3.5 dB | -5.2 dB |
| Half of the R600 packets lost, SNR at the mean power | -4.2 dB | -4.1 dB | -3.6 dB |
| Half of the R600 packets lost, SNR at the peak power | 4.5 dB | 1.7 dB | 0.4 dB |

- The best level is flat: 1.1 gives this receiver another 0.2 dB, 0.85 costs R600 something. Most of
  the gain comes from the lower level, about 0.3 dB of it from 8 turns instead of 3.
- A receiver that decodes in one pass, as that of 4.0.4070, loses more by the distortion: 0.4 dB with
  R300 and 0.7 dB with R600. At the same peak power it still gains 1.5 and 1.2 dB. That is why the
  level is not lower. Other programs and modems have not been tried.
- To filter only what is cut off, and not the signal, comes to the same within 0.2 dB.
- The mean power is about 2 dB higher at the same level.

Packets lost with this transmitter and the receiver as it is (test `figures`), SNR at the mean
power; 200 packets per value with 540 bytes, about the most in a packet of a connection with R600:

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

## Long packets

The receiver gives up a packet whose steps look like noise (`LOST` in `src/rpr/receive.rs`). In
4.0.4071 the limits, 0.67 for R300 and 0.912 for R600, were too near to weak signals: the longer the
packet, the sooner its average falls below once. With the transmitter as it is and 540 bytes, R600
lost 66 % at -2.5 dB and 29 % at -2 dB, now none. With 0.65 and 0.90 as many packets come as
without the rule.

## R600 recommended

Every packet recommends to the other station the speed for its answers, by how regular the phase
steps were (`FAST` in `src/rpr/receive.rs`). With the iterative decoder the limit went from 0.925 to
0.895:

| Channel | SNR in dB | 4.0.4070 | 4.0.4071 | now |
|---|---|---|---|---|
| Noise | -2 | 0 % | 11 % | 0 % |
| Noise | -1.5 | 0 % | 96 % | 12 % |
| Noise | -1 | 0 % | 99 % | 88 % |
| Noise | 0 | 95 % | 100 % | 100 % |
| Fading | 0 | 3 % | 32 % | 17 % |
| Fading | 3 | 72 % | 97 % | 93 % |
| Fading | 6 | 100 % | 100 % | 100 % |

(After packets with R300, 200 to 400 per value.) "Now" is with the same limit: the harder cutting
makes the steps less regular, and R600 needs 0.5 dB more. A lower limit would follow the whole gain
in noise, but recommend R600 more often with fading at 0 dB, where three quarters of its packets are
lost, and sooner to other transmitters as well.

## Wrong packets and noise

- An FCS of 16 bits fits wrong bytes once in 65536 times, and the iterative decoder asks it in every
  pass. In trials that believed it at once, 2 wrong packets came out of some ten thousand. Now a
  packet is taken only when the decoder expects less than half a wrong bit in it, or reads it twice:
  none in 12800.
- In 3.3 hours of noise alone there was no frame. The channel was taken for busy for 142 s in all, 1.2 %
  of the time.
- A packet that is not read takes the decoder 0.02 to 0.1 s on a fast PC, one of 825 bytes 0.2 s at
  most. In 4.0.4071 that was 1.5 s, as the processor came to numbers with which it reckons slowly.
  A Raspberry Pi has not been tried.
