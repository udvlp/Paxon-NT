//! One sound device for several modems: what is recorded goes to each of them, of the channel it
//! listens to ([`Taps`]), and what they play is put together, each on its channels ([`Mixer`]).
//! [`Pool`] keeps the devices open now, so that a second modem joins one instead of opening it
//! again (which ALSA refuses).

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use crate::{Side, SoundError};

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The devices open now, by name; each closes when nobody holds it any more.
pub(crate) struct Pool<T>(Mutex<Vec<(String, Weak<T>)>>);

impl<T> Pool<T> {
    pub(crate) const fn new() -> Pool<T> {
        Pool(Mutex::new(Vec::new()))
    }

    /// The device `name` as it is open, unless it has failed (`failed`), else opened with
    /// `open`. One at a time: two modems that start together open it once.
    pub(crate) fn join(
        &self,
        name: &str,
        failed: impl Fn(&T) -> bool,
        open: impl FnOnce() -> Result<T, SoundError>,
    ) -> Result<Arc<T>, SoundError> {
        let mut list = lock(&self.0);
        list.retain(|(_, d)| d.upgrade().is_some_and(|d| !failed(&d)));
        if let Some(d) = list.iter().find(|(n, _)| n == name).and_then(|(_, d)| d.upgrade()) {
            return Ok(d);
        }
        let device = Arc::new(open()?);
        list.push((name.to_string(), Arc::downgrade(&device)));
        Ok(device)
    }
}

/// One that listens to a recording device: its side and where the samples go.
struct Tap {
    id: u64,
    side: Side,
    tx: Sender<Vec<f32>>,
}

/// Those that listen to a recording device.
#[derive(Default)]
pub(crate) struct Taps {
    list: Vec<Tap>,
    next: u64,
}

impl Taps {
    pub(crate) fn join(&mut self, side: Side) -> (u64, Receiver<Vec<f32>>) {
        let (tx, rx) = mpsc::channel();
        self.next += 1;
        self.list.push(Tap { id: self.next, side, tx });
        (self.next, rx)
    }

    pub(crate) fn leave(&mut self, id: u64) {
        self.list.retain(|t| t.id != id);
    }

    /// Hands a block of the device with `channels` channels to each listener.
    pub(crate) fn hand_out<T: Copy>(&self, data: &[T], channels: usize, f: impl Fn(T) -> f32) {
        for t in &self.list {
            let first = (t.side as usize).min(channels - 1);
            let _ = t.tx.send(data.iter().skip(first).step_by(channels).map(|&x| f(x)).collect());
        }
    }
}

/// What one modem plays: the side (None: all channels), the samples waiting and when the last
/// one handed to the device will have been played.
struct Voice {
    id: u64,
    side: Option<Side>,
    queue: VecDeque<f32>,
    ends: Option<Instant>,
}

/// What the modems play on one device.
#[derive(Default)]
pub(crate) struct Mixer {
    voices: Vec<Voice>,
    next: u64,
}

impl Mixer {
    pub(crate) fn join(&mut self, side: Option<Side>) -> u64 {
        self.next += 1;
        self.voices.push(Voice { id: self.next, side, queue: VecDeque::new(), ends: None });
        self.next
    }

    pub(crate) fn leave(&mut self, id: u64) {
        self.voices.retain(|v| v.id != id);
    }

    pub(crate) fn play(&mut self, id: u64, samples: &[f32]) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.queue.extend(samples);
        }
    }

    /// Samples of `id` are waiting or not yet out of the device.
    pub(crate) fn playing(&self, id: u64, now: Instant) -> bool {
        let v = self.voices.iter().find(|v| v.id == id);
        v.is_some_and(|v| !v.queue.is_empty() || v.ends.is_some_and(|t| now < t))
    }

    /// Fills `data` for a device with `channels` channels and `rate` frames a second, which are
    /// heard from `start` on; silence where nothing waits.
    pub(crate) fn fill<T: Copy>(
        &mut self,
        data: &mut [T],
        channels: usize,
        rate: f64,
        start: Instant,
        f: impl Fn(f32) -> T,
    ) {
        let frames = data.len() / channels;
        for v in self.voices.iter_mut().filter(|v| !v.queue.is_empty()) {
            let length = v.queue.len().min(frames) as f64 / rate;
            v.ends = Some(start + Duration::from_secs_f64(length));
        }
        for frame in data.chunks_mut(channels) {
            // the left and the right channel, and those of a device that has more
            let (mut left, mut right, mut rest) = (0.0, 0.0, 0.0);
            for v in &mut self.voices {
                let x = v.queue.pop_front().unwrap_or(0.0);
                left += if v.side == Some(Side::Right) { 0.0 } else { x };
                right += if v.side == Some(Side::Left) { 0.0 } else { x };
                rest += if v.side.is_some() { 0.0 } else { x };
            }
            for (c, out) in frame.iter_mut().enumerate() {
                let x: f32 = match c {
                    0 => left,
                    1 => right,
                    _ => rest,
                };
                *out = f(x.clamp(-1.0, 1.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two modems on a card: each hears its side; one that has left gets nothing more.
    #[test]
    fn each_listener_gets_its_side() {
        let mut taps = Taps::default();
        let (_, left) = taps.join(Side::Left);
        let (id, right) = taps.join(Side::Right);
        taps.hand_out(&[1, 2, 3, 4], 2, |x: i32| x as f32);
        assert_eq!(left.try_recv().unwrap(), [1.0, 3.0]);
        assert_eq!(right.try_recv().unwrap(), [2.0, 4.0]);
        taps.leave(id);
        taps.hand_out(&[5, 6], 2, |x: i32| x as f32);
        assert_eq!(left.try_recv().unwrap(), [5.0]);
        assert!(right.try_recv().is_err());
    }

    /// What the modems play at the same time: each on its side, without a side on all channels;
    /// each knows when its own samples are out.
    #[test]
    fn each_voice_plays_on_its_side() {
        let now = Instant::now();
        let mut m = Mixer::default();
        let left = m.join(Some(Side::Left));
        let right = m.join(Some(Side::Right));
        let all = m.join(None);
        m.play(left, &[0.25, 0.25]);
        m.play(right, &[0.5]);
        let mut data = [9.0f32; 9];
        m.fill(&mut data, 3, 1.0, now, |x| x);
        assert_eq!(data, [0.25, 0.5, 0.0, 0.25, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let secs = Duration::from_secs;
        assert!(m.playing(left, now + secs(1)) && !m.playing(left, now + secs(2)));
        assert!(m.playing(right, now) && !m.playing(right, now + secs(1)));
        assert!(!m.playing(all, now));
        // more than full scale is limited
        m.play(all, &[0.75]);
        m.play(left, &[0.75]);
        let mut data = [9.0f32; 3];
        m.fill(&mut data, 3, 1.0, now, |x| x);
        assert_eq!(data, [1.0, 0.75, 0.75]);
        // one that leaves amid its samples is not heard any more
        m.play(left, &[0.5]);
        m.leave(left);
        m.fill(&mut data, 3, 1.0, now, |x| x);
        assert_eq!(data, [0.0; 3]);
        assert!(!m.playing(left, now));
    }

    /// A device is opened once for all, again after it has failed or everybody has let go.
    #[test]
    fn a_device_is_opened_once() {
        let pool: Pool<(u32, Mutex<bool>)> = Pool::new();
        let join = |name, n| {
            pool.join(name, |d| *lock(&d.1), || Ok((n, Mutex::new(false)))).map(|d| (d.0, d))
        };
        let a = join("USB", 1).unwrap();
        assert_eq!(join("USB", 2).unwrap().0, 1);
        assert_eq!(join("Line", 3).unwrap().0, 3);
        *lock(&a.1.1) = true;
        let b = join("USB", 4).unwrap();
        assert_eq!((b.0, join("USB", 5).unwrap().0), (4, 4));
        drop((a, b));
        assert_eq!(join("USB", 6).unwrap().0, 6);
        let none = pool.join("X", |_| false, || Err(SoundError::NotBuilt));
        assert!(none.is_err());
        assert_eq!(join("X", 7).unwrap().0, 7);
    }
}
