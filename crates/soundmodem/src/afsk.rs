//! The AFSK demodulator (1200 baud Bell 202, 300 baud on HF).
//!
//! The signal is brought down to a lower sample rate and through a band pass around the tones
//! (at 1200 baud a long one without window: sharp edges). Several paths demodulate it side by
//! side, and a frame any of their slicers decodes counts. Each path mixes its signal with an
//! oscillator at the mark and one at the space frequency (in phase and quadrature each) and
//! low-pass filters it (at 1200 baud with a root-raised-cosine response): the amplitudes of the
//! two tones. Its slicers, each with its own bit clock and HDLC, cope with tones that arrive at
//! different levels (the twist of pre- and de-emphasis): one with a decision-feedback AGC (the
//! level of each tone is tracked while that tone is decided, and each amplitude is taken
//! relative to its own level), others that compare the mark amplitude with the space amplitude
//! times fixed gains, spaced evenly on a logarithmic scale.
//!
//! The paths at 1200 baud: the signal; the signal hard-limited (only its sign) in front of a
//! band pass of its own, all levels alike, which gains frames on flat audio; the signal with
//! both tones taken 100 Hz lower and 100 Hz higher, for senders whose tones are off.
//!
//! The decision-feedback AGC, the hard limiter in front of the band pass and running several
//! demodulators side by side follow the techniques of Ion Todirel, W7ION (libmodem). The
//! parameters were tuned on the WA8LMF TNC Test CD (`tests::tune_cd`).

use crate::clock::BitClock;
use crate::decoders::{Decoders, Found};
use crate::filter::{
    Decimator, Fir, Oscillator, Window, bandpass, lowpass, odd_taps, root_raised_cosine,
};

/// What a path takes from the signal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Input {
    /// The signal after the band pass.
    Filtered,
    /// The signal hard-limited (its sign only), then through a band pass of its own.
    Limited,
}

/// One way of demodulating the signal, with its own slicers.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Path {
    pub(crate) input: Input,
    /// Hz added to both tones.
    pub(crate) detune: f32,
    /// A slicer with a decision-feedback AGC: its time constants of mark and space in bits.
    pub(crate) feedback: Option<(f32, f32)>,
    /// Slicers with these fixed gains of the space amplitude.
    pub(crate) gains: Vec<f32>,
}

/// The parameters of the demodulator; [`Params::for_baud`] gives those Paxon uses.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Params {
    /// The cutoff of the tone filters as a part of the baud rate.
    pub(crate) lowpass: f32,
    /// Tone filters with a root-raised-cosine response of this roll-off instead of the
    /// windowed sinc with the cutoff [`Params::lowpass`].
    pub(crate) rrc: Option<f32>,
    /// The length of the tone filters in bits.
    pub(crate) span: f32,
    /// A band pass in front of the mixers, from the lower tone to the upper one widened by
    /// this part of the baud rate on each side.
    pub(crate) bandpass: Option<f32>,
    /// The length of the band pass in bits.
    pub(crate) bandpass_span: f32,
    /// The window of the band pass.
    pub(crate) window: Window,
    pub(crate) paths: Vec<Path>,
}

/// `n` gains from `lo` to `hi`, evenly spaced on a logarithmic scale.
pub(crate) fn gains(n: usize, lo: f32, hi: f32) -> Vec<f32> {
    (0..n).map(|i| lo * (hi / lo).powf(i as f32 / (n - 1) as f32)).collect()
}

/// The time constants of the decision-feedback AGC in bits: mark, space.
const FEEDBACK: (f32, f32) = (2.5, 4.0);
/// Hz by which the tones of the further paths at 1200 baud lie off.
const DETUNE: f32 = 100.0;

impl Params {
    pub(crate) fn for_baud(baud: f32) -> Params {
        if baud < 600.0 { Params::hf() } else { Params::vhf() }
    }

    /// 1200 baud, as tuned on the test CD.
    pub(crate) fn vhf() -> Params {
        let path = |input, detune| Path {
            input,
            detune,
            feedback: Some(FEEDBACK),
            gains: gains(9, 0.33, 3.0),
        };
        Params {
            lowpass: 0.5,
            rrc: Some(0.35),
            span: 2.5,
            bandpass: Some(0.15),
            bandpass_span: 16.0,
            window: Window::Rectangular,
            paths: vec![
                path(Input::Filtered, 0.0),
                path(Input::Limited, 0.0),
                path(Input::Filtered, -DETUNE),
                path(Input::Filtered, DETUNE),
            ],
        }
    }

    /// 300 baud: a wide band pass, as HF signals come mistuned by some Hz (no recordings to
    /// tune it on).
    pub(crate) fn hf() -> Params {
        Params {
            lowpass: 0.62,
            rrc: None,
            span: 2.5,
            bandpass: Some(0.3),
            bandpass_span: 1.5,
            window: Window::Blackman,
            paths: vec![Path {
                input: Input::Filtered,
                detune: 0.0,
                feedback: Some(FEEDBACK),
                gains: vec![0.5, 1.0, 2.0],
            }],
        }
    }
}

#[derive(Debug, Clone)]
enum Decision {
    /// Mark and space each relative to its level, tracked while the tone is decided.
    Feedback { alpha_mark: f32, alpha_space: f32, mark: f32, space: f32 },
    /// Mark against space times the gain.
    Gain(f32),
}

#[derive(Debug, Clone)]
struct Slicer {
    decision: Decision,
    last: f32,
    clock: BitClock,
    decoders: Decoders,
}

impl Slicer {
    fn soft(&mut self, m: f32, s: f32) -> f32 {
        let soft = match &mut self.decision {
            Decision::Feedback { alpha_mark, alpha_space, mark, space } => {
                if self.last > 0.0 {
                    *mark += *alpha_mark * (m - *mark);
                } else {
                    *space += *alpha_space * (s - *space);
                }
                m / mark.max(1e-9) - s / space.max(1e-9)
            }
            Decision::Gain(g) => m - *g * s,
        };
        self.last = soft;
        soft
    }

    fn push(&mut self, m: f32, s: f32, found: &mut Vec<Found>) {
        let soft = self.soft(m, s);
        if let Some(level) = self.clock.push(soft) {
            self.decoders.push(level, level, found);
        }
    }

    fn reset(&mut self) {
        if let Decision::Feedback { mark, space, .. } = &mut self.decision {
            *mark = 1e-3;
            *space = 1e-3;
        }
        self.last = 0.0;
        self.clock.reset();
        self.decoders.reset();
    }
}

/// The mixers and tone filters: the amplitudes of mark and space.
#[derive(Debug, Clone)]
struct Correlator {
    mark: Oscillator,
    space: Oscillator,
    /// Mark I and Q, space I and Q.
    filters: [Fir; 4],
}

impl Correlator {
    fn push(&mut self, x: f32) -> (f32, f32) {
        let (mc, ms) = self.mark.next();
        let (sc, ss) = self.space.next();
        let [mi, mq, si, sq] = &mut self.filters;
        let (mi, mq) = (mi.push(x * mc), mq.push(x * ms));
        let (si, sq) = (si.push(x * sc), sq.push(x * ss));
        ((mi * mi + mq * mq).sqrt(), (si * si + sq * sq).sqrt())
    }

    fn reset(&mut self) {
        self.mark.reset();
        self.space.reset();
        self.filters.iter_mut().for_each(Fir::reset);
    }
}

#[derive(Debug, Clone)]
struct Running {
    /// For [`Input::Limited`]: its band pass.
    limited: Option<Fir>,
    correlator: Correlator,
    slicers: Vec<Slicer>,
}

#[derive(Debug, Clone)]
pub(crate) struct Afsk {
    decimator: Option<Decimator>,
    bandpass: Option<Fir>,
    paths: Vec<Running>,
}

impl Afsk {
    /// For the tones `mark` and `space` (Hz) at `baud`; the samples come at `fs`, they are
    /// demodulated at about `rate`; `il2p_crc`: IL2P packets must carry the trailing CRC.
    pub(crate) fn new(
        mark: f32,
        space: f32,
        baud: f32,
        (fs, rate): (f32, f32),
        params: &Params,
        il2p_crc: bool,
    ) -> Afsk {
        let factor = ((fs / rate).floor() as usize).max(1);
        let keep = mark.max(space) + baud;
        let decimator = (factor > 1).then(|| Decimator::new(fs, factor, keep));
        let fs = fs / factor as f32;
        let spb = fs / baud;
        let taps = match params.rrc {
            Some(beta) => root_raised_cosine(beta, spb, odd_taps(params.span * spb)),
            None => lowpass(params.lowpass * baud, fs, odd_taps(params.span * spb)),
        };
        let slicer = |decision| Slicer {
            decision,
            last: 0.0,
            clock: BitClock::new(baud, fs, 6),
            decoders: Decoders::new(il2p_crc),
        };
        let alpha = |bits: f32| 1.0 - (-1.0 / (bits * spb)).exp();
        let band = |margin: f32| {
            let (lo, hi) = (mark.min(space) - margin * baud, mark.max(space) + margin * baud);
            let n = odd_taps(params.bandpass_span * spb);
            Fir::new(bandpass(lo.max(50.0), hi, fs, n, params.window))
        };
        let paths = params
            .paths
            .iter()
            .map(|p| {
                let correlator = Correlator {
                    mark: Oscillator::new(mark + p.detune, fs),
                    space: Oscillator::new(space + p.detune, fs),
                    filters: std::array::from_fn(|_| Fir::new(taps.clone())),
                };
                let mut slicers: Vec<Slicer> = p
                    .feedback
                    .iter()
                    .map(|&(m, s)| {
                        slicer(Decision::Feedback {
                            alpha_mark: alpha(m),
                            alpha_space: alpha(s),
                            mark: 1e-3,
                            space: 1e-3,
                        })
                    })
                    .collect();
                slicers.extend(p.gains.iter().map(|&g| slicer(Decision::Gain(g))));
                let limited =
                    (p.input == Input::Limited).then(|| band(params.bandpass.unwrap_or(0.3)));
                Running { limited, correlator, slicers }
            })
            .collect();
        Afsk { decimator, bandpass: params.bandpass.map(band), paths }
    }

    /// The next sample; the frames it completes go to `found`.
    pub(crate) fn push(&mut self, x: f32, found: &mut Vec<Found>) {
        let raw = match &mut self.decimator {
            Some(d) => match d.push(x) {
                Some(x) => x,
                None => return,
            },
            None => x,
        };
        let filtered = match &mut self.bandpass {
            Some(b) => b.push(raw),
            None => raw,
        };
        for path in &mut self.paths {
            let x = match &mut path.limited {
                Some(b) => b.push(if raw >= 0.0 { 1.0 } else { -1.0 }),
                None => filtered,
            };
            let (m, s) = path.correlator.push(x);
            for slicer in &mut path.slicers {
                slicer.push(m, s, found);
            }
        }
    }

    /// A slicer of the first path is locked: the others see the same signals and, with
    /// every further slicer, add to false alarms in noise.
    pub(crate) fn dcd(&self) -> bool {
        self.paths.first().is_some_and(|p| p.slicers.iter().any(|s| s.clock.dcd()))
    }

    /// How regular the bits come ([`BitClock::regularity`]), of the first path's best slicer.
    pub(crate) fn regularity(&self) -> f32 {
        let slicers = self.paths.first().map(|p| p.slicers.as_slice()).unwrap_or_default();
        slicers.iter().map(|s| s.clock.regularity()).fold(0.0, f32::max)
    }

    pub(crate) fn reset(&mut self) {
        if let Some(d) = &mut self.decimator {
            d.reset();
        }
        if let Some(b) = &mut self.bandpass {
            b.reset();
        }
        for path in &mut self.paths {
            if let Some(b) = &mut path.limited {
                b.reset();
            }
            path.correlator.reset();
            path.slicers.iter_mut().for_each(Slicer::reset);
        }
    }
}
