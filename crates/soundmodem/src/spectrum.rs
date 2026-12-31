//! The spectrum of the recording, line by line, for a waterfall.

use std::f32::consts::TAU;

use crate::{Mode, rpr};

/// The lines per second.
const LINES: u32 = 10;

/// Makes the lines: each the loudest of its part of the spectrum, over about a tenth of a
/// second (in the audio range; at 9600 baud over less, for three times the width).
#[derive(Debug, Clone)]
pub struct Spectrum {
    top: u16,
    /// The window (Hann), as long as the transform.
    window: Vec<f32>,
    /// cos and sin of the first half of the circle.
    turns: Vec<[f32; 2]>,
    /// The first bin of each column, and the one after the last column.
    columns: Vec<usize>,
    /// The last samples, and how many are missing for the next line.
    samples: Vec<f32>,
    missing: usize,
    /// From one line to the next.
    step: usize,
}

impl Spectrum {
    /// The columns of a line.
    pub const WIDTH: usize = 256;

    /// For `mode` with a recording of `fs` samples per second.
    pub fn new(mode: Mode, fs: u32) -> Spectrum {
        let top = match mode {
            Mode::Afsk1200 | Mode::Rpr300 | Mode::Rpr600 => 3000,
            Mode::G3ruh9600 => 8000,
        };
        let size = (fs as usize * Self::WIDTH / usize::from(top)).next_power_of_two();
        let turn = |i: usize| TAU * i as f32 / size as f32;
        let bin = |column: usize| {
            let hz = f32::from(top) * column as f32 / Self::WIDTH as f32;
            ((hz * size as f32 / fs as f32).round() as usize).min(size / 2)
        };
        Spectrum {
            top,
            window: (0..size).map(|i| 0.5 - 0.5 * turn(i).cos()).collect(),
            turns: (0..size / 2).map(|i| [turn(i).cos(), turn(i).sin()]).collect(),
            columns: (0..=Self::WIDTH).map(bin).collect(),
            samples: Vec::with_capacity(size),
            missing: size,
            step: (fs / LINES).max(1) as usize,
        }
    }

    /// The end of a line in Hz; it begins at 0.
    pub fn top(&self) -> u16 {
        self.top
    }

    /// Where the signal of `mode` lies, in Hz: its two tones, or the outer ones of its
    /// carriers; none for a signal from 0 Hz on.
    pub fn marks(mode: Mode) -> Vec<u16> {
        match (mode.tones(), mode.robust()) {
            (Some(t), _) => vec![t.mark as u16, t.space as u16],
            (None, Some(_)) => rpr::EDGES.to_vec(),
            (None, None) => Vec::new(),
        }
    }

    /// Takes samples received; `line` gets each line that is complete, in steps of half a dB: 255
    /// is a tone at the end of the sound card's range.
    pub fn push(&mut self, mut samples: &[f32], mut line: impl FnMut([u8; Spectrum::WIDTH])) {
        let size = self.window.len();
        while !samples.is_empty() {
            let (now, later) = samples.split_at(self.missing.min(samples.len()));
            self.samples.extend_from_slice(now);
            self.missing -= now.len();
            samples = later;
            self.samples.drain(..self.samples.len().saturating_sub(size));
            if self.missing == 0 {
                line(self.line());
                self.missing = self.step;
            }
        }
    }

    /// The recording had a gap: what was before it is no longer looked at.
    pub fn restart(&mut self) {
        self.samples.clear();
        self.missing = self.window.len();
    }

    fn line(&self) -> [u8; Self::WIDTH] {
        let mut x: Vec<[f32; 2]> =
            self.samples.iter().zip(&self.window).map(|(s, w)| [s * w, 0.0]).collect();
        transform(&mut x, &self.turns);
        // (a tone at the end of the range has half of the window's sum, which is half its length)
        let full = (x.len() as f32 / 4.0).powi(2);
        std::array::from_fn(|c| {
            let from = self.columns[c];
            let to = self.columns[c + 1].max(from + 1);
            let loudest = x[from..to].iter().map(|[a, b]| a * a + b * b).fold(0.0, f32::max);
            let db = 10.0 * (loudest / full).max(1e-13).log10();
            (255.0 + 2.0 * db).round().clamp(0.0, 255.0) as u8
        })
    }
}

/// The discrete Fourier transform of `x` in place; its length is a power of two, and `turns`
/// has cos and sin of half as many steps around the circle.
fn transform(x: &mut [[f32; 2]], turns: &[[f32; 2]]) {
    let n = x.len();
    if n < 2 {
        return;
    }
    let shift = usize::BITS - n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> shift;
        if i < j {
            x.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        let stride = n / (2 * half);
        for block in x.chunks_exact_mut(2 * half) {
            let (low, high) = block.split_at_mut(half);
            for (k, (a, b)) in low.iter_mut().zip(high).enumerate() {
                let [c, s] = turns[k * stride];
                let turned = [b[0] * c + b[1] * s, b[1] * c - b[0] * s];
                *b = [a[0] - turned[0], a[1] - turned[1]];
                *a = [a[0] + turned[0], a[1] + turned[1]];
            }
        }
        half *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Modulator;
    use std::time::Duration;

    fn lines(mode: Mode, fs: u32, samples: &[f32]) -> Vec<[u8; Spectrum::WIDTH]> {
        let mut s = Spectrum::new(mode, fs);
        let mut lines = Vec::new();
        // (in the pieces of a sound card)
        samples.chunks(441).for_each(|piece| s.push(piece, |l| lines.push(l)));
        lines
    }

    fn column(hz: f32, top: f32) -> usize {
        (hz / top * Spectrum::WIDTH as f32) as usize
    }

    /// A tone stands in the column of its frequency with its level, whatever the sample rate.
    #[test]
    fn a_tone_has_its_place_and_level() {
        for fs in [8000, 11025, 44100, 48000, 96000] {
            for hz in [300.0, 1500.0, 2700.0] {
                let tone = |i: u32| 0.1 * (TAU * hz * i as f32 / fs as f32).sin();
                let samples: Vec<f32> = (0..fs).map(tone).collect();
                let lines = lines(Mode::Rpr300, fs, &samples);
                assert!((8..=10).contains(&lines.len()), "{fs}: {}", lines.len());
                for l in lines {
                    let at = (0..l.len()).max_by_key(|&i| l[i]).unwrap();
                    assert!(at.abs_diff(column(hz, 3000.0)) <= 1, "{fs} {hz}: {at}");
                    // -20 dB, up to 1.5 dB less between two bins
                    assert!((211..=216).contains(&l[at]), "{fs} {hz}: {}", l[at]);
                    let far = l[column(2000.0, 3000.0)];
                    assert!(far < 100, "{fs} {hz}: {far} beside the tone");
                }
            }
        }
    }

    /// A packet of Robust Packet lies between the marks.
    #[test]
    fn robust_packet_lies_between_its_marks() {
        let m = Modulator::new(Mode::Rpr600, 48000);
        let ms = Duration::from_millis;
        let samples = m.transmission(&[vec![0x55; 60]], ms(100), ms(50));
        let marks = Spectrum::marks(Mode::Rpr600);
        let [from, to] = [marks[0], marks[1]].map(|hz| column(hz.into(), 3000.0));
        let lines = lines(Mode::Rpr600, 48000, &samples);
        let l = lines[lines.len() / 2];
        let strongest = *l.iter().max().unwrap();
        for (i, &v) in l.iter().enumerate() {
            if !(from - 6..=to + 6).contains(&i) {
                assert!(v + 40 < strongest, "{i}: {v}, {strongest}");
            }
        }
        for edge in [from, to] {
            let near = l[edge - 3..=edge + 3].iter().max().unwrap();
            assert!(strongest - near < 30, "{edge}: {near}, {strongest}");
        }
    }

    /// After a gap a line needs its whole length again.
    #[test]
    fn a_gap_begins_anew() {
        let mut s = Spectrum::new(Mode::Afsk1200, 48000);
        let mut n = 0;
        s.push(&[0.0; 4000], |_| n += 1);
        s.restart();
        s.push(&[0.0; 4000], |_| n += 1);
        assert_eq!(n, 0);
        s.push(&[0.0; 96], |_| n += 1);
        assert_eq!(n, 1);
        assert_eq!(Spectrum::new(Mode::G3ruh9600, 48000).top(), 8000);
        assert!(Spectrum::marks(Mode::G3ruh9600).is_empty());
    }
}
