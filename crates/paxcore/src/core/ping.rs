//! Pings ([`Command::Ping`](crate::Command::Ping)): a TEST command that the other station sends
//! back (AX.25 2.2, 4.3.3.8), without a link. Each command is one frame with one answer
//! ([`Event::PingResult`]).
//!
//! The time counts from when the frame is handed over until its answer is here: with the wait for
//! the channel and both transmissions. A station before AX.25 2.2 may not answer at all.
//!
//! An extension may have pings of its own, which the device sends and waits for.

use std::time::{Duration, Instant};

use ax25::{Callsign, FrameKind};
use devices::hostmode::{self as hm, LinkCommand};

use super::Core;
use crate::api::{ConnectError, Event, RequestId};
use crate::ids::PortId;
use crate::link::{Monitored, connect_error};

/// So long an answer may take once the frame has gone out, and so much longer for each
/// digipeater.
const ANSWER: Duration = Duration::from_secs(10);
/// So long a frame may wait for the channel.
const CHANNEL: Duration = Duration::from_secs(60);

/// What the answer is known by.
enum Answer {
    Frame {
        my: Callsign,
        to: Callsign,
        info: Vec<u8>,
    },
    /// The device tells of it, with this number.
    Device(u32),
}

/// A ping that waits for its answer.
struct Ping {
    request: RequestId,
    port: PortId,
    answer: Answer,
    sent: Instant,
    /// None: the frame has gone out.
    mark: Option<ax25::Mark>,
    /// The answer may take so long.
    wait: Duration,
    until: Instant,
}

/// The pings under way.
#[derive(Default)]
pub(super) struct Pings {
    waiting: Vec<Ping>,
    /// Counts the frames: what comes back for one before does not count.
    number: u32,
}

impl Pings {
    /// When [`Core::run_pings`] has something to do next.
    pub(super) fn timer(&self) -> Option<Instant> {
        self.waiting.iter().map(|p| p.until).min()
    }
}

impl Core {
    /// Sends a TEST frame; an own call without SSID stands for its first one.
    pub(super) fn ping(&mut self, request: RequestId, port: PortId, my_call: &str, path: &str) {
        if let Err(e) = self.start_ping(request, port, my_call, path) {
            self.events.push(Event::PingResult { request, ms: None, error: Some(e) });
        }
    }

    fn start_ping(
        &mut self,
        request: RequestId,
        port: PortId,
        my_call: &str,
        path: &str,
    ) -> Result<(), ConnectError> {
        let pi = self.port_index(port).ok_or(ConnectError::NoDevice)?;
        if !self.ports[pi].running || self.is_lent(port) {
            return Err(ConnectError::DeviceError);
        }
        let my_call = self.ssid_candidates(my_call).into_iter().next().unwrap_or_default();
        let my = Callsign::parse(&my_call).ok_or(ConnectError::Unknown)?;
        let (to, via) = ax25::parse_path(path).ok_or(ConnectError::Unknown)?;
        let number = self.pings.number.wrapping_add(1);
        // (the time tells it from one of a run before)
        let time = self.now.wall.time();
        let info =
            format!("Paxon {:02}{:02}{:02}-{number}", time.hour(), time.minute(), time.second());
        let info = info.into_bytes();
        let sent = self.now.at;
        let wait = ANSWER * (1 + via.len() as u32);
        if let Some(d) = self.ports[pi].device().filter(|d| d.pings()) {
            let deadline = sent + CHANNEL;
            let command =
                LinkCommand::Ping { request: number, my_call, path: path.into(), deadline };
            if !d.command(command) {
                return Err(ConnectError::DeviceError);
            }
            self.pings.number = number;
            // (the device says so itself before)
            let until = deadline + wait * 2;
            let answer = Answer::Device(number);
            self.pings.waiting.push(Ping { request, port, answer, sent, mark: None, wait, until });
            return Ok(());
        }
        // (layer 2 is in the device: no frames of one's own)
        let frame = self.ports[pi].frame().ok_or(ConnectError::NoDevice)?;
        let mark = frame.engine.send_test(&my_call, path, &info).ok_or(ConnectError::Unknown)?;
        self.pings.number = number;
        self.pings.waiting.push(Ping {
            request,
            port,
            answer: Answer::Frame { my, to, info },
            sent,
            mark: Some(mark),
            wait,
            until: sent + CHANNEL,
        });
        Ok(())
    }

    /// A frame of `port`: the answer to a ping? One without the information field sent says that
    /// it was too long for the station.
    pub(super) fn ping_heard(&mut self, port: PortId, m: &Monitored) {
        let Monitored::Frame { frame: f, sent: false } = m else { return };
        if self.pings.waiting.is_empty()
            || f.kind() != FrameKind::TEST
            || f.cmd
            || f.via.iter().any(|d| !d.repeated)
        {
            return;
        }
        let answers = |p: &Ping| {
            let Answer::Frame { my, to, info } = &p.answer else { return false };
            (p.port, *to, *my) == (port, f.src, f.dest) && (f.info.is_empty() || f.info == *info)
        };
        if let Some(i) = self.pings.waiting.iter().position(answers) {
            self.ping_over(i, Ok(true));
        }
    }

    /// The device of `port` tells the result of its ping.
    pub(super) fn ping_told(
        &mut self,
        port: PortId,
        number: u32,
        result: Result<bool, hm::ConnectError>,
    ) {
        let is = |p: &Ping| p.port == port && matches!(p.answer, Answer::Device(n) if n == number);
        if let Some(i) = self.pings.waiting.iter().position(is) {
            self.ping_over(i, result.map_err(connect_error));
        }
    }

    /// The ping `i` has its result: whether the answer is here.
    fn ping_over(&mut self, i: usize, result: Result<bool, ConnectError>) {
        let p = self.pings.waiting.remove(i);
        let ms = self.now.at.saturating_duration_since(p.sent).as_millis();
        let ms = (result == Ok(true)).then(|| u32::try_from(ms).unwrap_or(u32::MAX));
        self.events.push(Event::PingResult { request: p.request, ms, error: result.err() });
    }

    /// Gives up what has got no answer in time.
    pub(super) fn run_pings(&mut self) {
        let Core { pings, ports, events, now, .. } = self;
        pings.waiting.retain_mut(|p| {
            let port = ports.iter_mut().find(|e| e.no == p.port && e.running);
            let Some(port) = port else {
                let error = Some(ConnectError::DeviceError);
                events.push(Event::PingResult { request: p.request, ms: None, error });
                return false;
            };
            if let (Some(mark), Some(frame)) = (p.mark, port.frame())
                && frame.is_out(mark)
            {
                (p.mark, p.until) = (None, now.at + p.wait);
            }
            let waits = now.at < p.until;
            if !waits {
                events.push(Event::PingResult { request: p.request, ms: None, error: None });
            }
            waits
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::api::{Command, Settings};
    use crate::port::LoopbackPort;
    use crate::testing::{TestCore, TestNet};
    use crate::{MyCall, NoExtensions};

    const SEC: Duration = Duration::from_secs(1);

    fn core(net: &TestNet, call: &str, port: LoopbackPort) -> TestCore {
        let my_calls = vec![MyCall::new(call, &[3, 5])];
        let settings = Settings { my_calls, ..Settings::default() };
        let c = net.core(settings, Arc::new(NoExtensions));
        c.send(c.devices().add_port(PortId(1), Box::new(port), Default::default(), Vec::new()));
        net.settle();
        c
    }

    fn ping(c: &TestCore, id: u32, port: u32, path: &str) {
        c.send(Command::Ping {
            request: RequestId(id),
            port: PortId(port),
            my_call: "DG1FAZ".into(),
            path: path.into(),
        });
    }

    fn results(c: &TestCore) -> Vec<(u32, Option<u32>, Option<ConnectError>)> {
        let of = |e| match e {
            Event::PingResult { request, ms, error } => Some((request.0, ms, error)),
            _ => None,
        };
        c.take_events().into_iter().filter_map(of).collect()
    }

    #[test]
    fn a_station_answers_a_ping() {
        let net = TestNet::new();
        let (here, there, _) = LoopbackPort::pair("here", "there");
        let a = core(&net, "DG1FAZ", here);
        let b = core(&net, "DB0TST", there);
        ping(&a, 1, 1, "DB0TST-3");
        net.advance(SEC * 5);
        let got = results(&a);
        assert!(matches!(got[..], [(1, Some(ms), None)] if ms < 5000), "{got:?}");

        // nobody there, through a digipeater that is not: the answer may take 20 s
        b.send(Command::RemovePort { port: PortId(1) });
        net.settle();
        ping(&a, 2, 1, "DB0TST-3 DB0XYZ");
        net.advance(SEC * 18);
        assert_eq!(results(&a), []);
        net.advance(SEC * 8);
        assert_eq!(results(&a), [(2, None, None)]);

        // what cannot be sent is said at once
        ping(&a, 3, 1, "no-call");
        ping(&a, 4, 9, "DB0TST-3");
        ping(&a, 5, 1, "DB0TST-3");
        a.send(Command::RemovePort { port: PortId(1) });
        net.settle();
        let gone = Some(ConnectError::DeviceError);
        let errors =
            [(3, None, Some(ConnectError::Unknown)), (4, None, Some(ConnectError::NoDevice))];
        assert_eq!(results(&a), [errors[0], errors[1], (5, None, gone)]);
    }
}
