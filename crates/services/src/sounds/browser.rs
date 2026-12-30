//! The player in a browser: its Web Audio plays each sound once the one before it has ended.

use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use web_sys::{AudioBufferSourceNode, AudioContext};

use super::{
    AudioBackend, Signal, SoundEvent, SoundSetting, SoundSettingsSource, TONE_RATE,
    pc_speaker_steps, resolve, synthesize,
};

/// ([`Sounds::shutdown`] waits for nothing.)
pub const SHUTDOWN_WAIT: Duration = Duration::ZERO;

/// Sounds may wait this long (seconds) behind those before them; further ones are dropped.
const QUEUE: f64 = 8.0;

#[derive(Default)]
struct Output {
    /// Made soon after the first key or click ([`Sounds::new`]). A browser plays nothing before the user has done something in
    /// the page; what comes earlier is not heard.
    context: Option<AudioContext>,
    /// When the sounds given so far have ended (the context's time), and whether the last one is of
    /// low priority.
    until: f64,
    low_priority: bool,
    /// The sounds that may still play, to end them.
    playing: Vec<AudioBufferSourceNode>,
}

thread_local! {
    static OUTPUT: RefCell<Output> = RefCell::default();
}

/// Plays the sounds of the program.
#[derive(Debug, Default)]
pub struct Sounds;

impl Output {
    fn context(&mut self) -> Option<AudioContext> {
        if self.context.is_none() {
            self.context = AudioContext::new().ok();
        }
        let c = self.context.clone()?;
        if c.state() == web_sys::AudioContextState::Suspended {
            if !portable::was_used() {
                // (its clock stands still: what is given to it would all come at once later)
                let waiting = c.clone();
                portable::on_gesture(move || drop(waiting.resume()));
                return None;
            }
            let _ = c.resume();
        }
        Some(c)
    }

    /// `samples` after the sounds that play and wait.
    fn queue(&mut self, samples: &[f32], rate: f32) -> Option<()> {
        let c = self.context()?;
        let length = u32::try_from(samples.len()).ok().filter(|&n| n > 0)?;
        let buffer = c.create_buffer(1, length, rate).ok()?;
        buffer.copy_to_channel(samples, 0).ok()?;
        self.add(&c, &buffer)
    }

    fn add(&mut self, c: &AudioContext, buffer: &web_sys::AudioBuffer) -> Option<()> {
        let source = c.create_buffer_source().ok()?;
        source.set_buffer(Some(buffer));
        source.connect_with_audio_node(&c.destination()).ok()?;
        let at = self.until.max(c.current_time());
        source.start_with_when(at).ok()?;
        self.until = at + buffer.duration();
        // (the last few are enough: those before have ended)
        if self.playing.len() > 16 {
            self.playing.drain(..8);
        }
        self.playing.push(source);
        Some(())
    }

    fn stop(&mut self) {
        for s in self.playing.drain(..) {
            #[allow(deprecated)]
            let _ = s.stop();
        }
        self.until = 0.0;
    }
}

/// Plays the WAV file `path`; the browser reads it.
fn play_wav(path: &Path) {
    let Ok(bytes) = portable::fs::read(path) else { return };
    let Some(context) = OUTPUT.with_borrow_mut(Output::context) else { return };
    let data = js_sys::Uint8Array::from(bytes.as_slice()).buffer();
    let Ok(decoded) = context.decode_audio_data(&data) else { return };
    portable::spawn(async move {
        if let Ok(buffer) = wasm_bindgen_futures::JsFuture::from(decoded).await {
            OUTPUT.with_borrow_mut(|o| o.add(&context, &buffer.into()));
        }
    });
}

/// How long after the first key or click the browser's audio is opened.
const OPENING: Duration = Duration::from_millis(100);

impl Sounds {
    /// Opening the audio holds the page for a quarter of a second in some browsers: not with the
    /// first sound, before what the user has clicked is drawn, but after it.
    pub fn new() -> Self {
        portable::on_gesture(|| {
            portable::after(OPENING, || drop(OUTPUT.with_borrow_mut(Output::context)));
        });
        Sounds
    }

    pub fn with_backend(_: Box<dyn AudioBackend>) -> Self {
        Sounds
    }

    /// Plays `event` for a connection with `call` (`None`: no connection). False if nothing is
    /// set up for it, or it was dropped because another sound plays or too many wait.
    pub fn play_event(
        &self,
        event: SoundEvent,
        call: Option<&str>,
        src: &dyn SoundSettingsSource,
    ) -> bool {
        self.play(event, resolve(event, call, src))
    }

    /// Plays `event` with this setting.
    pub fn play(&self, event: SoundEvent, setting: SoundSetting) -> bool {
        if !setting.audible() {
            return false;
        }
        let info = event.info();
        let taken = OUTPUT.with_borrow_mut(|o| {
            let Some(c) = o.context() else { return false };
            let left = o.until - c.current_time();
            let busy = left > 0.0 && (!o.low_priority || info.low_priority);
            if left > QUEUE || (info.parallel && busy) {
                return false;
            }
            o.low_priority = info.low_priority;
            true
        });
        if !taken {
            return false;
        }
        match setting.signal {
            Signal::Wave => play_wav(&setting.wav_file),
            Signal::PcSpeaker => {
                let samples = synthesize(&pc_speaker_steps(event), TONE_RATE);
                OUTPUT.with_borrow_mut(|o| o.queue(&samples, TONE_RATE as f32));
            }
            _ => {}
        }
        true
    }

    /// The simple beep of a system.
    pub fn beep(&self) {
        let samples = synthesize(&[super::Step::Tone { hz: 800, ms: 120 }], TONE_RATE);
        OUTPUT.with_borrow_mut(|o| o.queue(&samples, TONE_RATE as f32));
    }

    /// Plays the WAV file `path` at once: the sounds playing now are cut off (the test play of the
    /// settings).
    pub fn play_now(&self, path: &Path) {
        OUTPUT.with_borrow_mut(Output::stop);
        play_wav(path);
    }

    /// The page closes: nothing to wait for.
    pub fn shutdown(&self, _: Duration) {
        OUTPUT.with_borrow_mut(Output::stop);
    }
}
