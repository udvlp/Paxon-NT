//! Ports that hear the same radio channel, two TNCs on one frequency say. Each has a layer 2 of
//! its own, so both would take a connect, and the one without the link would answer DM to what
//! belongs to the link of the other. Here one of them answers and the other only listens.
//!
//! Nobody sets this up: a frame that two ports receive with the same bytes within [`COPY`] shows
//! that they share the channel. UI frames do not show it, as a node sends its beacon on all its
//! channels at once. Ports without a radio channel (AXUDP, AXIP) have no part in it, nor have those
//! whose layer 2 is in the device or with a borrower.

use std::collections::VecDeque;

use ax25::{AirTime, Concern, Frame, FrameKind};

use super::Core;
use crate::ids::PortId;

/// So far apart (ms) the copies of one transmission come in at most: a slow serial line or the
/// decoder of a soundmodem holds one of them back. A frame that is repeated comes later.
const COPY: u64 = 2_000;
/// Two ports count as on one channel for so long (ms) after the last frame both have heard.
const SHARED: u64 = 30 * 60 * 1_000;
/// So many connects or disconnects are left to the port with the link though it has not heard
/// them; then the one that has answers.
const LEFT: u32 = 2;
/// The same for other frames while nothing has shown that the two share the channel.
const LEFT_UNPROVEN: u32 = 3;

/// A frame received.
struct Copy {
    at: u64,
    raw: Vec<u8>,
    heard: Vec<PortId>,
    /// The port that has dealt with it.
    by: Option<PortId>,
}

/// What is known of two ports.
struct Pair {
    ports: (PortId, PortId),
    /// When both have heard the same frame last.
    shared: Option<u64>,
    /// The frames the first has left to the second that the second has not heard since it heard
    /// one last, and the other way round.
    left: (u32, u32),
}

#[derive(Default)]
pub(super) struct SameChannel {
    copies: VecDeque<Copy>,
    pairs: Vec<Pair>,
}

impl SameChannel {
    fn pair(&mut self, a: PortId, b: PortId) -> &mut Pair {
        let is = |p: &Pair| p.ports == (a, b) || p.ports == (b, a);
        let i = self.pairs.iter().position(is).unwrap_or_else(|| {
            self.pairs.push(Pair { ports: (a, b), shared: None, left: (0, 0) });
            self.pairs.len() - 1
        });
        &mut self.pairs[i]
    }

    fn is_shared(&mut self, a: PortId, b: PortId, now: u64) -> bool {
        self.pair(a, b).shared.is_some_and(|t| now < t + SHARED)
    }

    /// The frames `from` has left to `to` unheard.
    fn left(&mut self, from: PortId, to: PortId) -> &mut u32 {
        let p = self.pair(from, to);
        if p.ports.0 == from { &mut p.left.0 } else { &mut p.left.1 }
    }

    /// The port starts anew or goes to another frequency.
    pub(super) fn forget(&mut self, port: PortId) {
        self.pairs.retain(|p| p.ports.0 != port && p.ports.1 != port);
    }

    /// Whether `port`, to which the frame means `concern`, takes it. `others`: the other ports
    /// with a radio channel, and what it means to them.
    fn takes(
        &mut self,
        port: PortId,
        concern: Concern,
        others: &[(PortId, Concern)],
        raw: &[u8],
        now: u64,
    ) -> bool {
        while self.copies.front().is_some_and(|c| now >= c.at + COPY) {
            self.copies.pop_front();
        }
        let ui = ax25::is_ui(raw);
        let known = self.copies.iter().position(|c| c.raw == raw && !c.heard.contains(&port));
        let i = known.unwrap_or_else(|| {
            let c = Copy { at: now, raw: raw.to_vec(), heard: Vec::new(), by: None };
            self.copies.push_back(c);
            self.copies.len() - 1
        });
        let by = self.copies[i].by;
        for q in self.copies[i].heard.clone() {
            *self.left(q, port) = 0;
            if !ui {
                self.pair(port, q).shared = Some(now);
            }
        }
        self.copies[i].heard.push(port);
        let takes = concern != Concern::Answers || self.answers(port, by, others, raw, now);
        if takes && concern != Concern::Nothing {
            self.copies[i].by = Some(port);
        }
        takes
    }

    /// Whether `port`, which has no link for the frame but would answer it, does so; `by`: the
    /// port that has dealt with the same frame.
    fn answers(
        &mut self,
        port: PortId,
        by: Option<PortId>,
        others: &[(PortId, Concern)],
        raw: &[u8],
        now: u64,
    ) -> bool {
        let ui = ax25::is_ui(raw);
        if let Some(q) = by
            && (!ui || self.is_shared(port, q, now))
        {
            return false;
        }
        let Some(&(q, _)) = others.iter().find(|(_, c)| *c == Concern::Link) else { return true };
        let shared = self.is_shared(port, q, now);
        let begins_or_ends = Frame::decode(raw).is_some_and(|f| {
            matches!(f.kind(), FrameKind::SABM | FrameKind::SABME | FrameKind::DISC)
        });
        let most = match (begins_or_ends || ui, shared) {
            // the station may come on both channels
            (true, false) => return true,
            (true, true) => LEFT,
            (false, true) => u32::MAX,
            (false, false) => LEFT_UNPROVEN,
        };
        let left = self.left(port, q);
        if *left >= most {
            return true;
        }
        *left += 1;
        false
    }
}

impl Core {
    /// Whether port `pi` takes the frame received; if not, another port on the same channel
    /// does, and this one only listens.
    pub(super) fn takes_frame(&mut self, pi: usize, raw: &[u8]) -> bool {
        let port = self.ports[pi].no;
        let on_air = self.ports.iter_mut().filter_map(|p| {
            let (no, running) = (p.no, p.running);
            let f = p.frame().filter(|f| running && !f.is_lent())?;
            (f.engine.params().air != AirTime::Off).then(|| (no, f.engine.concern(raw)))
        });
        let all: Vec<(PortId, Concern)> = on_air.collect();
        let Some(&(_, concern)) = all.iter().find(|(no, _)| *no == port) else { return true };
        if all.len() < 2 {
            return true;
        }
        let others: Vec<_> = all.into_iter().filter(|(no, _)| *no != port).collect();
        let now = self.time().ms;
        self.same_channel.takes(port, concern, &others, raw, now)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use ax25::Callsign;
    use ax25::{Control, Supervisory, Unnumbered};

    use super::*;
    use crate::core::Input;
    use crate::port::{Port, PortError, PortInfo, PortSink};
    use crate::testing::{TestCore, TestNet};
    use crate::{MyCall, NoExtensions, Settings};

    const SEC: Duration = Duration::from_secs(1);
    const MS: Duration = Duration::from_millis(1);

    /// A port that notes what it sends.
    #[derive(Clone, Default)]
    struct Antenna(Arc<Mutex<Vec<Vec<u8>>>>);

    impl Port for Antenna {
        fn open(&mut self, _sink: PortSink) -> Result<PortInfo, PortError> {
            Ok(PortInfo::default())
        }
        fn send(&mut self, frame: &[u8]) {
            self.0.lock().unwrap().push(frame.to_vec());
        }
        fn close(&mut self) {}
    }

    struct Bed {
        net: TestNet,
        core: TestCore,
        sent: [Antenna; 2],
    }

    /// DG1FAZ with two ports, which repeat as digipeaters.
    fn bed(air: AirTime) -> Bed {
        let net = TestNet::new();
        let my_calls = vec![MyCall::new("DG1FAZ", &[0])];
        let core = net.core(Settings { my_calls, ..Settings::default() }, Arc::new(NoExtensions));
        let sent = [Antenna::default(), Antenna::default()];
        for (i, a) in sent.iter().enumerate() {
            let params = ax25::Params { air, digipeat: true, ..Default::default() };
            let port = PortId(i as u32);
            core.send(core.devices().add_port(port, Box::new(a.clone()), params, Vec::new()));
        }
        net.settle();
        Bed { net, core, sent }
    }

    fn frame(src: &str, dest: &str, control: Control, pf: bool) -> Vec<u8> {
        let (dest, via) = ax25::parse_path(dest).unwrap();
        let src = Callsign::parse(src).unwrap();
        Frame { dest, src, via, control, pf, cmd: true, v2: true, ..Frame::default() }.encode()
    }

    fn u(kind: Unnumbered) -> Vec<u8> {
        frame("DL1ABC", "DG1FAZ", Control::U(kind), true)
    }

    fn poll() -> Vec<u8> {
        frame("DL1ABC", "DG1FAZ", Control::S { kind: Supervisory::Rr, nr: 0 }, true)
    }

    impl Bed {
        /// The ports `ports` hear the frame, one after the other; which kinds each has sent a
        /// second later.
        fn hears(&self, ports: &[usize], raw: &[u8]) -> [Vec<FrameKind>; 2] {
            for &p in ports {
                self.core.with_core(|c| {
                    let (port, generation) = (c.ports[p].no, c.ports[p].generation);
                    let now = c.now;
                    c.handle(Input::Frame { port, generation, frame: raw.to_vec() }, now);
                });
                self.net.advance(50 * MS);
            }
            self.net.advance(SEC);
            self.taken()
        }

        fn taken(&self) -> [Vec<FrameKind>; 2] {
            [0, 1].map(|i| {
                let sent = std::mem::take(&mut *self.sent[i].0.lock().unwrap());
                let kinds = sent.iter().map(|f| Frame::decode(f).unwrap().kind());
                // (the connect text)
                kinds.filter(|k| *k != FrameKind::I).collect()
            })
        }
    }

    const RADIO: AirTime = AirTime::Rate(1200);

    /// Both hear a connect: one takes it, and the link stays with it whoever hears first.
    #[test]
    fn one_port_answers() {
        let b = bed(RADIO);
        assert_eq!(b.hears(&[0, 1], &u(Unnumbered::Sabm)), [vec![FrameKind::UA], vec![]]);
        b.net.advance(SEC * 3);
        b.taken();
        // the UA was lost, and the other port is faster now
        assert_eq!(b.hears(&[1, 0], &u(Unnumbered::Sabm)), [vec![FrameKind::UA], vec![]]);
        b.net.advance(SEC * 3);
        b.taken();
        assert_eq!(b.hears(&[1, 0], &poll()), [vec![FrameKind::RR], vec![]]);
        assert_eq!(b.hears(&[1], &poll()), [vec![], vec![]], "never a DM into the link");
        b.net.advance(SEC * 3);
        b.taken();
        assert_eq!(b.hears(&[1, 0], &u(Unnumbered::Disc)), [vec![FrameKind::UA], vec![]]);
        b.net.advance(SEC * 3);
        assert_eq!(b.hears(&[1, 0], &u(Unnumbered::Disc)), [vec![], vec![FrameKind::DM]]);
    }

    /// The port with the link does not hear the station any more: the other one answers its third
    /// connect.
    #[test]
    fn the_other_port_steps_in() {
        let b = bed(RADIO);
        b.hears(&[0, 1], &u(Unnumbered::Sabm));
        for answered in [false, false, true] {
            b.net.advance(SEC * 3);
            b.taken();
            let ua = b.hears(&[1], &u(Unnumbered::Sabm))[1].contains(&FrameKind::UA);
            assert_eq!(ua, answered);
        }
    }

    /// Nothing shows that the two share the channel: a station may connect on both. Nor does
    /// AXUDP have a part in it.
    #[test]
    fn two_channels_answer_both() {
        for (air, apart) in [(RADIO, SEC * 3), (AirTime::Off, MS)] {
            let b = bed(air);
            assert_eq!(b.hears(&[0], &u(Unnumbered::Sabm))[0], [FrameKind::UA]);
            b.net.advance(apart);
            b.taken();
            assert_eq!(b.hears(&[1], &u(Unnumbered::Sabm))[1], [FrameKind::UA]);
        }
        let b = bed(AirTime::Off);
        assert_eq!(b.hears(&[0, 1], &u(Unnumbered::Sabm)), [[FrameKind::UA], [FrameKind::UA]]);
    }

    /// A beacon heard on two channels is repeated on both, on one channel once.
    #[test]
    fn a_beacon_is_repeated_on_each_channel() {
        let beacon = frame("DL1ABC", "BEACON DG1FAZ", Control::U(Unnumbered::Ui), false);
        let b = bed(RADIO);
        assert_eq!(b.hears(&[0, 1], &beacon), [[FrameKind::UI], [FrameKind::UI]]);
        // a frame between two other stations shows that it is one channel
        let other = frame("DL1ABC", "DB0XYZ", Control::U(Unnumbered::Sabm), true);
        assert_eq!(b.hears(&[1, 0], &other), [vec![], vec![]]);
        b.net.advance(SEC * 3);
        assert_eq!(b.hears(&[0, 1], &beacon), [vec![FrameKind::UI], vec![]]);
    }
}
