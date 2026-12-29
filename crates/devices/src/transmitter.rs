//! The sound card as a transmitter: samples are played with the PTT keyed until they are out.

use std::io::{self, ErrorKind};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use soundcard::Playback;

use crate::OpenError;

/// The playing half of the sound card.
pub(crate) trait Player: Send {
    fn play(&self, samples: &[f32]) -> Result<(), String>;
    /// Samples are waiting or not yet out of the device.
    fn playing(&self) -> bool;
    /// Why the device plays no more (it is gone).
    fn failure(&self) -> Option<String> {
        None
    }
}

impl Player for Playback {
    fn play(&self, samples: &[f32]) -> Result<(), String> {
        Playback::play(self, samples)
    }

    fn playing(&self) -> bool {
        Playback::playing(self)
    }

    fn failure(&self) -> Option<String> {
        Playback::failure(self)
    }
}

pub(crate) type SetPtt = Box<dyn FnMut(bool) -> io::Result<()> + Send>;

/// The player and the PTT with its state; the writer keys it, the release thread lets it go.
pub(crate) struct Keyer {
    player: Box<dyn Player>,
    ptt: SetPtt,
    on: bool,
    /// When the samples given to the player should have been played.
    until: Instant,
    /// The PTT has failed (its device is gone), or the sound card no longer plays.
    failure: Option<String>,
}

impl Keyer {
    pub(crate) fn new(player: Box<dyn Player>, ptt: SetPtt) -> Keyer {
        Keyer { player, ptt, on: false, until: Instant::now(), failure: None }
    }

    /// Keys the transmitter and plays `samples`, which take `length`. Whatever failed, the port
    /// has gone with it ([`crate::is_gone`]) and is opened again: the kind a serial port gives
    /// (mostly `Other`) would end the device.
    fn send(&mut self, samples: &[f32], length: Duration, now: Instant) -> io::Result<()> {
        if !self.on {
            (self.ptt)(true).map_err(|e| io::Error::new(ErrorKind::NotConnected, e.to_string()))?;
            self.on = true;
            self.until = now;
        }
        self.until = self.until.max(now) + length;
        self.player.play(samples).map_err(|e| io::Error::new(ErrorKind::NotConnected, e))
    }

    /// Lets the PTT go once the samples are played, or `slack` after they should have been: a
    /// sound card that has stopped without an error would keep the transmitter keyed for ever.
    fn release(&mut self, slack: Duration, now: Instant) {
        if !self.on {
            return;
        }
        let playing = self.player.playing();
        if playing && now < self.until + slack {
            return;
        }
        self.on = false;
        if let Err(e) = (self.ptt)(false) {
            self.failure = Some(e.to_string());
        } else if playing {
            self.failure = Some("the sound card does not play".into());
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// How often the release thread looks whether the samples are played while the transmitter
/// is keyed.
const RELEASE_POLL: Duration = Duration::from_millis(5);

/// How much longer than its samples a transmission may keep the transmitter keyed.
const RELEASE_SLACK: Duration = Duration::from_secs(2);

/// Once the writer has gone the transmitter goes off after this long, also amid a
/// transmission (the device thread has waited for the end of a regular one).
const END_SLACK: Duration = Duration::from_millis(500);

/// The thread that lets the PTT go once the samples are played; it ends, the PTT let go,
/// when the writer is dropped. Without it nothing would let the PTT go after sending, so a
/// thread that cannot be started fails the opening.
fn spawn_release(keyer: Arc<Mutex<Keyer>>) -> io::Result<(Sender<()>, JoinHandle<()>)> {
    let (tx, rx) = mpsc::channel::<()>();
    let thread = std::thread::Builder::new().name("soundmodem-ptt".into()).spawn(move || {
        loop {
            let keyed = lock(&keyer).on;
            let wait = if keyed { RELEASE_POLL } else { Duration::from_secs(1) };
            if let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(wait) {
                break;
            }
            // under the lock: the writer keys and queues under it as well
            lock(&keyer).release(RELEASE_SLACK, Instant::now());
        }
        let mut k = lock(&keyer);
        k.until = k.until.min(Instant::now());
        while k.on {
            k.release(END_SLACK, Instant::now());
            drop(k);
            std::thread::sleep(RELEASE_POLL);
            k = lock(&keyer);
        }
    })?;
    Ok((tx, thread))
}

/// Samples go out through it with the PTT keyed. Dropped, it lets the PTT go.
pub(crate) struct Transmitter {
    keyer: Arc<Mutex<Keyer>>,
    /// Samples per second.
    rate: u32,
    /// The release thread and what wakes it; dropped, it ends the thread.
    release: Option<(Sender<()>, JoinHandle<()>)>,
}

impl Transmitter {
    pub(crate) fn new(keyer: Keyer, rate: u32) -> io::Result<Transmitter> {
        let keyer = Arc::new(Mutex::new(keyer));
        let release = Some(spawn_release(Arc::clone(&keyer))?);
        Ok(Transmitter { keyer, rate, release })
    }

    /// Plays `samples` after those still waiting. Err: the PTT or the sound card has failed.
    pub(crate) fn send(&self, samples: &[f32]) -> io::Result<()> {
        let length = Duration::from_secs_f64(samples.len() as f64 / f64::from(self.rate.max(1)));
        let mut k = lock(&self.keyer);
        if let Some(e) = k.failure.take() {
            return Err(io::Error::new(ErrorKind::NotConnected, e));
        }
        k.send(samples, length, Instant::now())?;
        drop(k);
        if let Some((wake, _)) = &self.release {
            let _ = wake.send(());
        }
        Ok(())
    }

    /// Whether the PTT is keyed.
    pub(crate) fn is_on(&self) -> bool {
        lock(&self.keyer).on
    }

    pub(crate) fn health(&self) -> Health {
        Health(Arc::clone(&self.keyer))
    }
}

impl Drop for Transmitter {
    /// The transmitter is off when the device has closed: the program may end then.
    fn drop(&mut self) {
        if let Some((wake, thread)) = self.release.take() {
            drop(wake);
            let _ = thread.join();
        }
    }
}

/// Tells who listens on the sound card whether the transmitter still works.
pub(crate) struct Health(Arc<Mutex<Keyer>>);

impl Health {
    /// Why it does not, once.
    pub(crate) fn failure(&self) -> Option<String> {
        let mut k = lock(&self.0);
        k.failure.take().or_else(|| k.player.failure())
    }
}

/// The transmitter on the sound card `device` has no thread for the PTT.
pub(crate) fn no_thread(device: &str, e: &io::Error) -> OpenError {
    let error = format!("no thread for the PTT: {e}");
    OpenError::Sound(soundcard::SoundError::Failed(device.to_string(), error))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A sound card whose samples are played when the test says so; what was done with it and
    /// the PTT, with the time.
    #[derive(Clone, Default)]
    pub(crate) struct Card {
        pub until: Arc<Mutex<Option<Instant>>>,
        /// It plays nothing any more, without an error.
        pub stuck: bool,
        pub log: Arc<Mutex<Vec<(&'static str, Instant)>>>,
    }

    impl Player for Card {
        fn play(&self, samples: &[f32]) -> Result<(), String> {
            let now = Instant::now();
            let mut until = self.until.lock().unwrap();
            let length = Duration::from_secs_f64(samples.len() as f64 / 48000.0);
            *until = Some(until.unwrap_or(now).max(now) + length);
            self.log.lock().unwrap().push(("play", now));
            Ok(())
        }

        fn playing(&self) -> bool {
            self.until.lock().unwrap().is_some_and(|t| self.stuck || Instant::now() < t)
        }
    }

    impl Card {
        pub fn keyer(&self) -> Keyer {
            let log = Arc::clone(&self.log);
            let ptt = move |on| {
                log.lock().unwrap().push((if on { "on" } else { "off" }, Instant::now()));
                Ok(())
            };
            Keyer::new(Box::new(self.clone()), Box::new(ptt))
        }

        pub fn steps(&self) -> Vec<&'static str> {
            self.log.lock().unwrap().iter().map(|l| l.0).collect()
        }

        pub fn at(&self, step: &str) -> Instant {
            self.log.lock().unwrap().iter().rfind(|l| l.0 == step).expect("step").1
        }
    }

    /// A PTT that cannot be keyed, whatever its error, has the port opened again: it does not
    /// end the device.
    #[test]
    fn a_ptt_that_refuses_does_not_end_the_device() {
        let ptt = |_| Err(io::Error::other("the transceiver refuses the PTT"));
        let mut k = Keyer::new(Box::new(Card::default()), Box::new(ptt));
        let e = k.send(&[0.0; 480], Duration::from_millis(10), Instant::now()).unwrap_err();
        assert!(e.to_string().contains("refuses") && !k.on);
        assert!(crate::error::is_gone(&crate::StreamError::Write(e)));
    }

    /// The transmitter goes off when the samples are played, however long they take; a sound
    /// card that has stopped does not keep it keyed, and counts as gone.
    #[test]
    fn a_stuck_sound_card_does_not_keep_the_transmitter_keyed() {
        let slack = RELEASE_SLACK;
        let long = Duration::from_secs(60);
        let now = Instant::now();
        let ago = |s| now.checked_sub(Duration::from_secs(s)).expect("uptime");
        let card = Card { stuck: true, ..Card::default() };
        let mut k = card.keyer();
        k.send(&[0.0; 480], long, ago(61)).unwrap();
        k.release(slack, now);
        assert!(k.on && k.failure.is_none(), "a long transmission is not cut off");
        k.release(slack, now + slack);
        assert!(!k.on && k.failure.is_some());
        assert_eq!(card.steps(), ["on", "play", "off"]);

        let card = Card::default();
        let w = Transmitter::new(card.keyer(), 48000).unwrap();
        w.send(&[0.0; 4800]).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(card.steps(), ["on", "play", "off"]);
        let keyed = card.at("off") - card.at("on");
        assert!(keyed >= Duration::from_millis(100), "{keyed:?}");
        assert!(lock(&w.keyer).failure.is_none());

        // dropped amid a transmission: the transmitter is off then, after a moment
        w.send(&vec![0.0; 480_000]).unwrap();
        let begun = Instant::now();
        drop(w);
        assert_eq!(card.steps(), ["on", "play", "off", "on", "play", "off"]);
        assert!(begun.elapsed() < Duration::from_secs(5));
    }
}
