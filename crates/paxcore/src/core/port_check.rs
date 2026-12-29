//! The check of a port ([`Command::CheckPort`](crate::Command::CheckPort)): what the core knows
//! of it already, judged. Nothing is sent and nothing waited for; what cannot be told is said
//! to be so.

use ax25::{AirTime, Version};
use config::DeviceKind;

use super::Core;
use crate::api::{PortFinding, PortPoint, SignalStats, Verdict};
use crate::ids::PortId;
use crate::port::DeviceStatus;

/// The peak of the recording is kept for one to two of these (ms).
const PEAK: u64 = 30_000;
/// A device with layer 2 in its TNC has had time to find it (ms): a resync of a TNC that is in
/// the middle of a block takes up to 15 s.
const TNC_STARTS: u64 = 20_000;
/// The sound card has had time to hand something over (ms).
const SOUND_STARTS: u64 = 5_000;
/// It hands over nothing in half duplex while the port sends: longer than that it does not
/// send (ms).
const SOUND_STOPS: u64 = 120_000;
/// A signal is on the channel now if the modem has said so in this time (ms).
const FRESH: u64 = 5_000;
/// No station sends as long without a break (ms).
const BUSY: u64 = 180_000;
/// A frame below this level is too weak, as the settings of the soundmodem show it (dB).
const LOW: i8 = -30;
/// Nothing was recorded, not even noise (dB).
const SILENCE: i8 = -99;
/// So many frames say how many of them are damaged, and so many percent are too many.
const ENOUGH_FRAMES: u32 = 20;
const TOO_MANY_DAMAGED: u32 = 20;
/// The stations heard in this time count (s).
const HEARD: u64 = 3600;
/// An I frame with 256 bytes, its address, checksum, flag and about the stuffed bits.
const FRAME_BITS: u64 = 280 * 8;
/// Nobody should send longer without a break (ms).
const LONG: u64 = 10_000;

/// The recording in a part of a minute.
#[derive(Clone, Copy, Debug, Default)]
struct Part {
    since: u64,
    /// The peak in dB, once something has come.
    peak: Option<i8>,
    /// How often the modem has told of it, and how often of a signal too strong.
    told: u32,
    clipped: u32,
}

/// What the check goes by besides what a port keeps anyway (times in ms).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Watch {
    /// The recording now, and in the time before.
    parts: [Part; 2],
    /// When the modem has told of it last.
    told: Option<u64>,
    /// It has heard a signal ever since.
    dcd: Option<u64>,
    /// The device has waited for the channel ever since.
    waits: Option<u64>,
}

impl Watch {
    pub(super) fn signal(&mut self, stats: &SignalStats, now: u64) {
        if now >= self.parts[0].since + PEAK || self.told.is_none() {
            self.parts = [Part { since: now, ..Part::default() }, self.parts[0]];
        }
        let part = &mut self.parts[0];
        part.peak = part.peak.max(Some(stats.level));
        part.told += 1;
        part.clipped += u32::from(stats.clipped);
        self.told = Some(now);
        self.dcd = stats.dcd.then(|| self.dcd.unwrap_or(now));
    }

    pub(super) fn waiting(&mut self, on: bool, now: u64) {
        self.waits = on.then(|| self.waits.unwrap_or(now));
    }

    fn peak(&self) -> i8 {
        self.parts.iter().filter_map(|p| p.peak).max().unwrap_or(SILENCE)
    }

    /// Too strong more than now and then.
    fn clips(&self) -> bool {
        let sum = |f: fn(&Part) -> u32| self.parts.iter().map(f).sum::<u32>();
        sum(|p| p.clipped) * 10 > sum(|p| p.told)
    }

    /// For how long the channel has been busy.
    fn busy(&self, now: u64) -> u64 {
        let fresh = self.told.is_some_and(|t| now < t + FRESH);
        let dcd = self.dcd.filter(|_| fresh);
        dcd.into_iter().chain(self.waits).map(|t| now.saturating_sub(t)).max().unwrap_or(0)
    }
}

/// How a device shows that its TNC is there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tnc {
    /// It has none.
    None,
    /// The device is ready only once the TNC has answered.
    Answers,
    /// It never says anything but what it has received.
    Mute,
}

fn tnc(kind: &DeviceKind) -> Tnc {
    match kind {
        DeviceKind::Kiss(_) | DeviceKind::Ipkiss(_) => Tnc::Mute,
        DeviceKind::Sixpack(_)
        | DeviceKind::Srp(_)
        | DeviceKind::Tnc7multi(_)
        | DeviceKind::Pr430(_)
        | DeviceKind::HostmodeSerial(_)
        | DeviceKind::Pactor(_)
        | DeviceKind::Direwolf(_)
        | DeviceKind::Agwpe(_) => Tnc::Answers,
        DeviceKind::Axudp(_)
        | DeviceKind::AxudpUsers(_)
        | DeviceKind::Axip(_)
        | DeviceKind::Flexnet(_)
        | DeviceKind::Aatis(_)
        | DeviceKind::Soundmodem(_)
        | DeviceKind::Addon(_)
        | DeviceKind::Paxon(_)
        | DeviceKind::Node(_) => Tnc::None,
    }
}

fn good(finding: PortFinding) -> PortPoint {
    PortPoint { verdict: Verdict::Good, finding }
}

fn bad(finding: PortFinding) -> PortPoint {
    PortPoint { verdict: Verdict::Bad, finding }
}

fn unknown(finding: PortFinding) -> PortPoint {
    PortPoint { verdict: Verdict::Unknown, finding }
}

impl Core {
    /// What can be told of port `no` now.
    pub(super) fn check_port(&self, no: PortId) -> Vec<PortPoint> {
        let kind = self.kinds.get(&no);
        let port = self.port_index(no).map(|i| &self.ports[i]);
        let (Some(port), Some(kind)) = (port, kind) else {
            // (one that has failed to open is gone from the ports, its state is not)
            let state = self.state.ports.get(&no).filter(|s| s.status == DeviceStatus::Error);
            return vec![match state {
                Some(s) => bad(PortFinding::Failed { text: s.detail.clone() }),
                None => unknown(PortFinding::Off),
            }];
        };
        let text = || self.state.ports.get(&no).map(|s| s.detail.clone()).unwrap_or_default();
        let tnc = tnc(kind);
        let opening = match &port.layer {
            super::Layer::Device(d) => {
                d.is_opening() || self.time().ms < port.status.1 + TNC_STARTS
            }
            _ => port.opening.is_some(),
        };
        match port.status.0 {
            _ if port.lost => return vec![bad(PortFinding::Failed { text: text() })],
            DeviceStatus::Error => return vec![bad(PortFinding::Failed { text: text() })],
            DeviceStatus::Init if !opening && tnc == Tnc::Answers => {
                return vec![good(PortFinding::Works), bad(PortFinding::TncSilent)];
            }
            DeviceStatus::Init => return vec![unknown(PortFinding::Opening)],
            DeviceStatus::Inactive => return vec![unknown(PortFinding::Off)],
            DeviceStatus::Ready => {}
        }

        let now = self.time().ms;
        let ready = now.saturating_sub(port.status.1);
        let heard = |secs| self.heard.count(no, secs, self.now.at) as u32;
        let mut points = vec![good(PortFinding::Works)];
        match tnc {
            Tnc::None => {}
            Tnc::Answers => points.push(good(PortFinding::TncAnswers)),
            Tnc::Mute if heard(u64::MAX) > 0 => points.push(good(PortFinding::TncAnswers)),
            Tnc::Mute => points.push(unknown(PortFinding::TncUnknown)),
        }
        let sound = matches!(kind, DeviceKind::Soundmodem(_) | DeviceKind::Addon(_));
        points.extend(self.check_sound(no, sound, ready, now));
        if self.is_lent(no) {
            // (what comes and goes is the borrower's)
            return points;
        }
        let minutes = (ready / 60_000).clamp(1, HEARD / 60) as u32;
        points.push(match heard(HEARD) {
            0 => unknown(PortFinding::HeardNothing { minutes }),
            stations => good(PortFinding::Heard { stations, minutes }),
        });
        points.extend(self.check_air_time(no, kind));
        points
    }

    /// What a modem at a sound card records, and what comes of it; `sound`: the port has one,
    /// and not only tells of one far away.
    fn check_sound(&self, no: PortId, sound: bool, ready: u64, now: u64) -> Vec<PortPoint> {
        let Some(port) = self.port_index(no).map(|i| &self.ports[i]) else { return Vec::new() };
        let watch = &port.watch;
        let busy = watch.busy(now);
        let busy = (busy >= BUSY)
            .then(|| bad(PortFinding::ChannelBusy { minutes: (busy / 60_000) as u32 }));
        let Some(s) = &port.signal else {
            let nothing = (sound && ready >= SOUND_STARTS).then(|| bad(PortFinding::NoSound));
            return nothing.into_iter().chain(busy).collect();
        };
        if sound && watch.told.is_some_and(|t| now >= t + SOUND_STOPS) {
            return vec![bad(PortFinding::NoSound)];
        }
        // the last frame says it best; before one only the worst can be told
        let level = match &s.last {
            _ if watch.clips() => bad(PortFinding::Overdriven),
            Some(f) if f.clipped => bad(PortFinding::Overdriven),
            Some(f) if f.level < LOW => bad(PortFinding::LevelLow { level: f.level }),
            Some(f) => good(PortFinding::LevelGood { level: f.level }),
            None if watch.peak() <= SILENCE => bad(PortFinding::Silence),
            None => unknown(PortFinding::LevelUnknown { level: watch.peak() }),
        };
        let frames = s.frames.saturating_add(s.damaged);
        let percent = u64::from(s.damaged) * 100 / u64::from(frames.max(1));
        let share = PortFinding::Damaged { percent: percent as u8, frames };
        let damaged = match () {
            _ if frames < ENOUGH_FRAMES => unknown(PortFinding::DamagedUnknown { frames }),
            _ if percent > u64::from(TOO_MANY_DAMAGED) => bad(share),
            _ => good(share),
        };
        vec![level, busy.unwrap_or(good(PortFinding::ChannelGood)), damaged]
    }

    /// Whether the speed, the window and TXDELAY fit together; None: no radio channel, or the
    /// device has layer 2.
    fn check_air_time(&self, no: PortId, kind: &DeviceKind) -> Option<PortPoint> {
        let engine = match &self.ports[self.port_index(no)?].layer {
            super::Layer::Frame(f) => &f.engine,
            _ => return None,
        };
        let params = engine.params();
        if params.air == AirTime::Off {
            return None;
        }
        let Some(rate) = engine.air_rate().filter(|&r| r > 0) else {
            return Some(unknown(PortFinding::AirTimeUnknown));
        };
        let frames = match params.version {
            Some(Version::Connect) => params.max_frame.max(params.max_frame_ext),
            _ => params.max_frame,
        };
        let ms = FRAME_BITS * u64::from(frames) * 1000 / u64::from(rate);
        let tx_delay = kind.clone().access_mut().map(|a| *a.tx_delay * 10);
        let long = ms > LONG;
        let ms = u32::try_from(ms).unwrap_or(u32::MAX);
        Some(match tx_delay {
            _ if long => bad(PortFinding::AirTimeLong { rate, frames, ms }),
            Some(tx_delay) if tx_delay > ms => {
                bad(PortFinding::TxDelayLong { rate, frames, ms, tx_delay })
            }
            _ => good(PortFinding::AirTimeGood { rate, frames, ms, tx_delay }),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;
    use crate::api::{Command, Event, HeardFrame, RequestId, Settings};
    use crate::core::Input;
    use crate::port::LoopbackPort;
    use crate::testing::{TestCore, TestNet};
    use crate::{MyCall, NoExtensions};

    const PORT: PortId = PortId(1);
    const SEC: Duration = Duration::from_secs(1);

    fn core(net: &TestNet, call: &str) -> TestCore {
        let my_calls = vec![MyCall::new(call, &[0])];
        let settings = Settings { my_calls, ..Settings::default() };
        net.core(settings, Arc::new(NoExtensions))
    }

    fn add(c: &TestCore, port: LoopbackPort, device: DeviceKind, params: ax25::Params) {
        let command = c.devices().add_port(PORT, Box::new(port), params, Vec::new());
        let Command::AddPort { port, saved, .. } = command else { unreachable!() };
        c.send(Command::AddPort { port, device, saved });
        c.net().settle();
    }

    fn radio(max_frame: u32, air: AirTime) -> ax25::Params {
        ax25::Params { max_frame, air, ..Default::default() }
    }

    fn check(c: &TestCore) -> Vec<PortPoint> {
        c.send(Command::CheckPort { request: RequestId(7), port: PORT });
        let of = |e| match e {
            Event::PortCheck { request: RequestId(7), port: PORT, points } => Some(points),
            _ => None,
        };
        c.take_events().into_iter().find_map(of).expect("no answer")
    }

    fn input(c: &TestCore, of: impl FnOnce(u64) -> Input) {
        c.with_core(|core| {
            let generation = core.ports[0].generation;
            let now = core.now;
            core.handle(of(generation), now);
        });
        c.net().settle();
    }

    /// The modem tells every second for `secs` seconds that it receives so.
    fn receives(c: &TestCore, secs: u32, stats: &SignalStats) {
        for _ in 0..secs {
            input(c, |generation| Input::Signal { port: PORT, generation, stats: stats.clone() });
            c.net().advance(SEC);
        }
    }

    fn soundmodem(net: &TestNet) -> TestCore {
        let c = core(net, "DG1FAZ");
        let (here, _, _) = LoopbackPort::pair("here", "there");
        let params = radio(2, AirTime::Rate(1200));
        add(&c, here, DeviceKind::Soundmodem(Default::default()), params);
        c
    }

    #[test]
    fn a_tnc_that_says_nothing_shows_by_what_it_receives() {
        let net = TestNet::new();
        let (here, there, _) = LoopbackPort::pair("here", "there");
        let (a, b) = (core(&net, "DG1FAZ"), core(&net, "DB0TST"));
        assert_eq!(check(&a), [unknown(PortFinding::Off)]);
        add(&a, here, DeviceKind::Kiss(Default::default()), radio(2, AirTime::Learn));
        add(&b, there, DeviceKind::Kiss(Default::default()), radio(2, AirTime::Learn));
        let start = [
            good(PortFinding::Works),
            unknown(PortFinding::TncUnknown),
            unknown(PortFinding::HeardNothing { minutes: 1 }),
            unknown(PortFinding::AirTimeUnknown),
        ];
        assert_eq!(check(&a), start);
        b.send(Command::Ping {
            request: RequestId(1),
            port: PORT,
            my_call: "DB0TST".into(),
            path: "DL1ABC".into(),
        });
        net.advance(SEC * 120);
        let got = check(&a);
        assert_eq!(got[1], good(PortFinding::TncAnswers));
        assert_eq!(got[2], good(PortFinding::Heard { stations: 1, minutes: 2 }));
        // heard long ago
        net.advance(SEC * 4000);
        assert_eq!(check(&a)[2], unknown(PortFinding::HeardNothing { minutes: 60 }));
    }

    #[test]
    fn a_device_that_does_not_work_has_nothing_more_to_tell() {
        let net = TestNet::new();
        let c = core(&net, "DG1FAZ");
        c.hold_jobs(true);
        let (here, _, _) = LoopbackPort::pair("here", "there");
        add(&c, here, DeviceKind::Sixpack(Default::default()), radio(2, AirTime::Learn));
        assert_eq!(check(&c), [unknown(PortFinding::Opening)]);
        c.hold_jobs(false);
        c.run_job();
        net.settle();
        assert_eq!(check(&c)[1], good(PortFinding::TncAnswers));
        input(&c, |generation| Input::PortStatus {
            port: PORT,
            generation,
            status: DeviceStatus::Init,
            detail: "COM3: keine Antwort".into(),
        });
        assert_eq!(check(&c), [good(PortFinding::Works), bad(PortFinding::TncSilent)]);
        let text = || "COM3 weg".to_string();
        input(&c, |generation| Input::PortLost { port: PORT, generation, text: text() });
        assert_eq!(check(&c), [bad(PortFinding::Failed { text: text() })]);
    }

    /// The device of a link port says itself that it is starting: its TNC gets the time for that
    /// from when the worker has come to it, before it counts as silent.
    #[test]
    fn a_hostmode_tnc_has_time_to_start() {
        struct Silent;
        impl crate::LinkDevice for Silent {
            fn command(&self, _: crate::LinkCommand) -> bool {
                true
            }
            fn close(&mut self, _: bool) {}
        }
        let net = TestNet::new();
        let c = core(&net, "DG1FAZ");
        c.hold_jobs(true);
        let open: crate::LinkOpener = Box::new(|_, _| Box::new(Silent));
        let command = c.devices().add_link_port(PORT, open, Default::default(), Vec::new());
        let Command::AddPort { port, saved, .. } = command else { unreachable!() };
        let device = DeviceKind::HostmodeSerial(Default::default());
        c.send(Command::AddPort { port, device, saved });
        net.advance(SEC * 60);
        assert_eq!(check(&c), [unknown(PortFinding::Opening)]);
        c.hold_jobs(false);
        net.settle();
        net.advance(SEC * 15);
        assert_eq!(check(&c), [unknown(PortFinding::Opening)]);
        net.advance(SEC * 10);
        assert_eq!(check(&c), [good(PortFinding::Works), bad(PortFinding::TncSilent)]);
        c.with_core(|core| core.port_status(PORT, DeviceStatus::Ready, String::new(), None));
        assert_eq!(check(&c)[1], good(PortFinding::TncAnswers));
    }

    #[test]
    fn the_level_and_the_frames_of_a_soundmodem() {
        let net = TestNet::new();
        let c = soundmodem(&net);
        assert!(!check(&c).contains(&bad(PortFinding::NoSound)));
        net.advance(SEC * 6);
        assert_eq!(check(&c)[1], bad(PortFinding::NoSound));

        let level = |level| SignalStats { level, ..SignalStats::default() };
        receives(&c, 5, &level(-99));
        assert_eq!(check(&c)[1], bad(PortFinding::Silence));
        receives(&c, 5, &level(-24));
        assert_eq!(check(&c)[1], unknown(PortFinding::LevelUnknown { level: -24 }));
        assert_eq!(check(&c)[2], good(PortFinding::ChannelGood));
        assert_eq!(check(&c)[3], unknown(PortFinding::DamagedUnknown { frames: 0 }));

        let heard = |level, frames, damaged| {
            let last = Some(HeardFrame { from: "DB0TST".into(), level, ..Default::default() });
            SignalStats { level: -40, frames, damaged, last, ..SignalStats::default() }
        };
        receives(&c, 1, &heard(-12, 18, 2));
        let got = check(&c);
        assert_eq!(got[1], good(PortFinding::LevelGood { level: -12 }));
        assert_eq!(got[3], good(PortFinding::Damaged { percent: 10, frames: 20 }));
        receives(&c, 1, &heard(-41, 30, 10));
        let got = check(&c);
        assert_eq!(got[1], bad(PortFinding::LevelLow { level: -41 }));
        assert_eq!(got[3], bad(PortFinding::Damaged { percent: 25, frames: 40 }));

        // a click is no matter, a signal too strong is, until a minute after it
        let loud = SignalStats { clipped: true, ..heard(-12, 30, 0) };
        receives(&c, 40, &heard(-12, 30, 0));
        receives(&c, 1, &loud);
        assert_eq!(check(&c)[1], good(PortFinding::LevelGood { level: -12 }));
        receives(&c, 10, &loud);
        assert_eq!(check(&c)[1], bad(PortFinding::Overdriven));
        receives(&c, 61, &heard(-12, 30, 0));
        assert_eq!(check(&c)[1], good(PortFinding::LevelGood { level: -12 }));

        // the sound card has gone silent
        net.advance(SEC * 125);
        assert_eq!(check(&c)[1], bad(PortFinding::NoSound));
    }

    #[test]
    fn a_channel_that_never_gets_free() {
        let net = TestNet::new();
        let c = soundmodem(&net);
        let busy = |dcd| SignalStats { level: -20, dcd, ..SignalStats::default() };
        receives(&c, 170, &busy(true));
        assert_eq!(check(&c)[2], good(PortFinding::ChannelGood));
        receives(&c, 80, &busy(true));
        assert_eq!(check(&c)[2], bad(PortFinding::ChannelBusy { minutes: 4 }));
        receives(&c, 1, &busy(false));
        receives(&c, 20, &busy(true));
        assert_eq!(check(&c)[2], good(PortFinding::ChannelGood));

        // a TNC says it by not sending
        let c = core(&net, "DG1FAZ");
        let (here, _, _) = LoopbackPort::pair("here", "there");
        add(&c, here, DeviceKind::Sixpack(Default::default()), radio(2, AirTime::Learn));
        input(&c, |generation| Input::Waiting { port: PORT, generation, on: true });
        net.advance(SEC * 200);
        assert!(check(&c).contains(&bad(PortFinding::ChannelBusy { minutes: 3 })));
        input(&c, |generation| Input::Waiting { port: PORT, generation, on: false });
        assert!(!check(&c).iter().any(|p| p.verdict == Verdict::Bad));
    }

    #[test]
    fn window_and_txdelay_have_to_fit_the_speed() {
        let of = |rate, max_frame, tx_delay| {
            let net = TestNet::new();
            let c = core(&net, "DG1FAZ");
            let (here, _, _) = LoopbackPort::pair("here", "there");
            let device = config::SoundmodemSettings { tx_delay, ..Default::default() };
            let params = radio(max_frame, AirTime::Rate(rate));
            add(&c, here, DeviceKind::Soundmodem(device), params);
            check(&c).pop().unwrap()
        };
        let tx_delay = Some(250);
        let fits = PortFinding::AirTimeGood { rate: 1200, frames: 2, ms: 3733, tx_delay };
        assert_eq!(of(1200, 2, 25), good(fits));
        let long = PortFinding::AirTimeLong { rate: 1200, frames: 7, ms: 13066 };
        assert_eq!(of(1200, 7, 25), bad(long));
        let slow = PortFinding::TxDelayLong { rate: 9600, frames: 1, ms: 233, tx_delay: 300 };
        assert_eq!(of(9600, 1, 30), bad(slow));

        // no radio channel: nothing to say
        let net = TestNet::new();
        let c = core(&net, "DG1FAZ");
        let (here, _, _) = LoopbackPort::pair("here", "there");
        add(&c, here, DeviceKind::Axudp(Default::default()), Default::default());
        let nothing = unknown(PortFinding::HeardNothing { minutes: 1 });
        assert_eq!(check(&c), [good(PortFinding::Works), nothing]);
    }

    #[test]
    fn a_lent_port_tells_only_of_its_device() {
        let net = TestNet::new();
        let c = soundmodem(&net);
        c.lent(vec![PORT]);
        net.settle();
        assert_eq!(check(&c), [good(PortFinding::Works)]);
    }
}
