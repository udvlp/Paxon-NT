//! FIR filters designed by the window method (windowed sinc, Blackman window), and the
//! oscillator of the mixers.

use std::f32::consts::PI;

/// A FIR filter with linear phase (symmetric taps).
#[derive(Debug, Clone)]
pub(crate) struct Fir {
    taps: Vec<f32>,
    /// The last samples twice over, so that the newest `taps.len()` of them are one slice.
    buf: Vec<f32>,
    /// Where the next sample goes.
    pos: usize,
}

impl Fir {
    pub(crate) fn new(taps: Vec<f32>) -> Fir {
        let n = taps.len();
        Fir { taps, buf: vec![0.0; 2 * n], pos: 0 }
    }

    /// Takes a sample without computing the output (a decimator computes only every n-th).
    pub(crate) fn store(&mut self, x: f32) {
        let n = self.taps.len();
        self.buf[self.pos] = x;
        self.buf[self.pos + n] = x;
        self.pos = if self.pos + 1 == n { 0 } else { self.pos + 1 };
    }

    /// The output for the samples stored so far.
    pub(crate) fn output(&self) -> f32 {
        let n = self.taps.len();
        // the newest n samples, the oldest first
        let window = &self.buf[self.pos..self.pos + n];
        self.taps.iter().zip(window).map(|(a, b)| a * b).sum()
    }

    /// Takes a sample and returns the output.
    pub(crate) fn push(&mut self, x: f32) -> f32 {
        self.store(x);
        self.output()
    }

    /// The delay of the filter in samples.
    pub(crate) fn delay(&self) -> usize {
        self.taps.len() / 2
    }

    pub(crate) fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }
}

/// The odd number of taps nearest to `n`, at least 3.
pub(crate) fn odd_taps(n: f32) -> usize {
    (n.round().max(3.0) as usize) | 1
}

fn blackman(i: usize, n: usize) -> f32 {
    window(Window::Blackman, i, n)
}

/// The window of a filter designed by the window method.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Window {
    Blackman,
    /// None: the sinc cut off (sharp edges, high side lobes).
    Rectangular,
}

fn window(w: Window, i: usize, n: usize) -> f32 {
    let x = 2.0 * PI * i as f32 / (n - 1) as f32;
    match w {
        Window::Blackman => 0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos(),
        Window::Rectangular => 1.0,
    }
}

/// A root-raised-cosine low pass for `spb` samples per symbol with the roll-off `beta`, `n`
/// taps, gain 1 at DC.
pub(crate) fn root_raised_cosine(beta: f32, spb: f32, n: usize) -> Vec<f32> {
    let m = (n - 1) as f32 / 2.0;
    let mut h: Vec<f32> = (0..n)
        .map(|i| {
            let t = (i as f32 - m) / spb;
            if t.abs() < 1e-6 {
                1.0 - beta + 4.0 * beta / PI
            } else if (t.abs() - 1.0 / (4.0 * beta)).abs() < 1e-4 {
                let a = PI / (4.0 * beta);
                beta / 2f32.sqrt() * ((1.0 + 2.0 / PI) * a.sin() + (1.0 - 2.0 / PI) * a.cos())
            } else {
                let num =
                    (PI * t * (1.0 - beta)).sin() + 4.0 * beta * t * (PI * t * (1.0 + beta)).cos();
                num / (PI * t * (1.0 - (4.0 * beta * t).powi(2)))
            }
        })
        .collect();
    let sum: f32 = h.iter().sum();
    h.iter_mut().for_each(|x| *x /= sum);
    h
}

fn sinc(x: f32) -> f32 {
    if x.abs() < 1e-9 { 1.0 } else { (PI * x).sin() / (PI * x) }
}

/// A low pass with the cutoff `fc` (Hz) at the sample rate `fs`, `n` taps, gain 1 at DC.
pub(crate) fn lowpass(fc: f32, fs: f32, n: usize) -> Vec<f32> {
    let m = (n - 1) as f32 / 2.0;
    let w = 2.0 * fc / fs;
    let mut h: Vec<f32> = (0..n).map(|i| w * sinc(w * (i as f32 - m)) * blackman(i, n)).collect();
    let sum: f32 = h.iter().sum();
    h.iter_mut().for_each(|x| *x /= sum);
    h
}

/// A band pass from `lo` to `hi` (Hz) at the sample rate `fs`, `n` taps with the window `w`,
/// gain 1 in the middle.
pub(crate) fn bandpass(lo: f32, hi: f32, fs: f32, n: usize, w: Window) -> Vec<f32> {
    let m = (n - 1) as f32 / 2.0;
    let (a, b) = (2.0 * lo / fs, 2.0 * hi / fs);
    let mut h: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 - m;
            (b * sinc(b * t) - a * sinc(a * t)) * window(w, i, n)
        })
        .collect();
    let g = gain(&h, (lo + hi) / 2.0, fs);
    h.iter_mut().for_each(|x| *x /= g);
    h
}

/// The gain of the taps `h` at the frequency `f`.
pub(crate) fn gain(h: &[f32], f: f32, fs: f32) -> f32 {
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, &x) in h.iter().enumerate() {
        let phase = 2.0 * PI * f / fs * i as f32;
        re += x * phase.cos();
        im += x * phase.sin();
    }
    (re * re + im * im).sqrt()
}

/// A decimator: a low pass below the new Nyquist frequency, computed for every `factor`-th
/// sample only.
#[derive(Debug, Clone)]
pub(crate) struct Decimator {
    fir: Fir,
    factor: usize,
    count: usize,
}

impl Decimator {
    /// From `fs` down by `factor`; the band up to `keep` Hz passes.
    pub(crate) fn new(fs: f32, factor: usize, keep: f32) -> Decimator {
        let out = fs / factor as f32;
        // the cutoff between the band kept and the new Nyquist frequency
        let fc = (keep + out / 2.0) / 2.0;
        let width = out / 2.0 - keep;
        // a Blackman window needs about 5.5 fs / n for its transition
        let n = odd_taps(5.5 * fs / width.max(1.0));
        Decimator { fir: Fir::new(lowpass(fc, fs, n)), factor, count: 0 }
    }

    pub(crate) fn push(&mut self, x: f32) -> Option<f32> {
        self.fir.store(x);
        self.count += 1;
        if self.count < self.factor {
            return None;
        }
        self.count = 0;
        Some(self.fir.output())
    }

    pub(crate) fn reset(&mut self) {
        self.fir.reset();
        self.count = 0;
    }
}

/// An oscillator: the phase in turns, cosine and sine of it.
#[derive(Debug, Clone)]
pub(crate) struct Oscillator {
    phase: f32,
    step: f32,
}

impl Oscillator {
    pub(crate) fn new(f: f32, fs: f32) -> Oscillator {
        Oscillator { phase: 0.0, step: f / fs }
    }

    /// Cosine and sine of the phase, then on to the next sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        let (s, c) = (2.0 * PI * self.phase).sin_cos();
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        (c, s)
    }

    pub(crate) fn reset(&mut self) {
        self.phase = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowpass_passes_low_and_stops_high() {
        let h = lowpass(1000.0, 48000.0, 201);
        assert!((gain(&h, 0.0, 48000.0) - 1.0).abs() < 1e-4);
        assert!(gain(&h, 300.0, 48000.0) > 0.99);
        assert!(gain(&h, 3000.0, 48000.0) < 0.001);
    }

    #[test]
    fn bandpass_passes_the_band() {
        let h = bandpass(1000.0, 2500.0, 48000.0, 301, Window::Blackman);
        assert!((gain(&h, 1750.0, 48000.0) - 1.0).abs() < 1e-3);
        assert!(gain(&h, 1500.0, 48000.0) > 0.99);
        assert!(gain(&h, 100.0, 48000.0) < 0.01);
        assert!(gain(&h, 6000.0, 48000.0) < 0.01);
    }

    #[test]
    fn root_raised_cosine_passes_half_the_symbol_rate() {
        // 1200 baud at 14.7 kHz, as the demodulator has it
        let fs = 14700.0;
        let h = root_raised_cosine(0.35, fs / 1200.0, 31);
        assert!(h.iter().zip(h.iter().rev()).all(|(a, b)| (a - b).abs() < 1e-6));
        assert!((gain(&h, 0.0, fs) - 1.0).abs() < 1e-4);
        assert!(gain(&h, 300.0, fs) > 0.8, "{}", gain(&h, 300.0, fs));
        assert!(gain(&h, 1200.0, fs) < 0.2, "{}", gain(&h, 1200.0, fs));
        // a tap at t = ±1/(4 beta) symbols takes the limit of the formula
        let h = root_raised_cosine(0.25, 10.0, 41);
        assert!(h.iter().all(|x| x.is_finite()));
        let (a, b, c) = (h[9], h[10], h[11]);
        assert!((b - (a + c) / 2.0).abs() < 0.1 * a.abs().max(c.abs()), "{a} {b} {c}");
    }

    /// The filter as a convolution: an impulse gives the taps back.
    #[test]
    fn fir_gives_its_taps_for_an_impulse() {
        let taps = vec![0.1, 0.2, 0.4, 0.2, 0.1];
        let mut f = Fir::new(taps.clone());
        let out: Vec<f32> = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0].iter().map(|&x| f.push(x)).collect();
        assert_eq!(&out[..5], &taps[..]);
        assert_eq!(out[5], 0.0);
        assert_eq!(f.delay(), 2);
    }

    /// The amplitude of a sine after the decimator, from its RMS.
    fn decimated(f: f32) -> f32 {
        let fs = 48000.0;
        let mut d = Decimator::new(fs, 4, 3000.0);
        let mut osc = Oscillator::new(f, fs);
        let out: Vec<f32> = (0..4800).filter_map(|_| d.push(osc.next().0)).collect();
        assert_eq!(out.len(), 1200);
        let tail = &out[600..];
        (2.0 * tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt()
    }

    #[test]
    fn decimator_keeps_the_band() {
        let a = decimated(2000.0);
        assert!((a - 1.0).abs() < 0.01, "{a}");
        // 10 kHz would alias to 2 kHz at 12 kHz: it is stopped
        let a = decimated(10000.0);
        assert!(a < 0.01, "{a}");
    }
}
