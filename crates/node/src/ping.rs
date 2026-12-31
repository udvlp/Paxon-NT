//! PING: the sysop at the prompt sends TEST frames to a station, which sends them back
//! (AX.25 2.2, 4.3.3.8), and reads how long each took. The next one goes out once the one before
//! is answered or given up. Any line ends it.

use ax25::{Callsign, Digi, Frame, FrameKind, Unnumbered};

use crate::route::Route;
use crate::{Action, Clock, LinkId, Node, Port};

/// The frames of a series.
const COUNT: usize = 5;
/// A frame is given up after so long, and so much more for each digipeater: the wait for the
/// channel is part of it.
const ANSWER: u64 = 15_000;
const DIGI: u64 = 10_000;
/// Series under way at a time.
const MAX_PINGS: usize = 20;

/// A series of frames.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Ping {
    link: LinkId,
    my: Callsign,
    to: Callsign,
    port: Port,
    via: Vec<Callsign>,
    /// What the frame under way carries, and when it went out.
    info: Vec<u8>,
    sent: u64,
    /// The ms of the frames before; None: no answer.
    results: Vec<Option<u64>>,
}

impl Ping {
    fn until(&self) -> u64 {
        self.sent + ANSWER + DIGI * self.via.len() as u64
    }

    /// The last line.
    fn summary(&self) -> String {
        let mut times: Vec<u64> = self.results.iter().flatten().copied().collect();
        times.sort_unstable();
        let sent = self.results.len();
        match (times.first(), times.last()) {
            (Some(least), Some(most)) => {
                let mean = times.iter().sum::<u64>() / times.len() as u64;
                let answered = times.len();
                format!("*** {sent} sent, {answered} answered, {least}/{mean}/{most} ms\r")
            }
            _ if sent == 0 => "*** ended\r".into(),
            _ => format!("*** {sent} sent, none answered (not every station knows TEST)\r"),
        }
    }
}

impl Node {
    /// `PING [port:]call [digipeaters]`. True: it runs, without a prompt.
    pub(crate) fn begin_ping(&mut self, now: Clock, link: LinkId, args: &[&str]) -> bool {
        match self.ping_way(&args.join(" ")) {
            Ok((my, to, Route { port, via })) => {
                let number = self.port_label(port);
                self.say(link, &format!("pinging {to} on port {number}...\r"));
                let (info, results) = (Vec::new(), Vec::new());
                let p = Ping { link, my, to, port, via, info, sent: now.ms, results };
                let p = self.send_ping(now, p);
                self.pings.push(p);
                true
            }
            Err(text) if text.starts_with("PING ") => {
                self.say(link, &airtext::usage(text));
                false
            }
            Err(text) => {
                self.say(link, &format!("*** {text}\r"));
                false
            }
        }
    }

    /// From where the frames go to which station, and how.
    fn ping_way(&self, line: &str) -> Result<(Callsign, Callsign, Route), &'static str> {
        let (port, path) = match line.split_once(':') {
            Some((port, path)) => {
                let port = port.trim().parse().ok().and_then(|n| self.config.by_number(n));
                (Some(port.ok_or("no such port")?.port), path)
            }
            None => (None, line),
        };
        if path.trim().is_empty() {
            return Err("PING [port:]call [digipeaters]");
        }
        let (to, via) = ax25::parse_path(path).ok_or("invalid callsign or too many digis")?;
        let via: Vec<Callsign> = via.iter().map(|d| d.call).collect();
        let ours = |c: &Callsign| self.config.calls.contains(c);
        if ours(&to) && self.config.station(to).is_none() || via.iter().any(ours) {
            return Err("loop detected");
        }
        let route = match port {
            Some(port) => Some(Route { port, via }),
            None => self.route(to, &via),
        };
        // (NET/ROM and the program have no frames, and a device with layer 2 of its own sends none)
        let on_air = |r: &Route| self.config.port(r.port).is_some_and(|p| !p.access);
        let route = route.filter(on_air).ok_or("can't route")?;
        if route.via.len() > ax25::MAX_DIGIS {
            return Err("too many digis");
        }
        if self.pings.len() >= MAX_PINGS {
            return Err("busy");
        }
        Ok((self.config.call().ok_or("can't route")?, to, route))
    }

    /// The next frame of the series.
    fn send_ping(&mut self, now: Clock, mut p: Ping) -> Ping {
        self.ping_number = self.ping_number.wrapping_add(1);
        // (the time tells it from one of a run before)
        p.info = format!("PaxNet {}-{}", now.unix, self.ping_number).into_bytes();
        p.sent = now.ms;
        let digi = |&call: &Callsign| Digi { call, repeated: false };
        let frame = Frame {
            src: p.my,
            dest: p.to,
            via: p.via.iter().map(digi).collect(),
            control: Unnumbered::Test.into(),
            v2: true,
            cmd: true,
            pf: true,
            info: p.info.clone(),
            ..Frame::default()
        };
        self.actions.push(Action::SendFrame { port: p.port, frame: frame.encode() });
        p
    }

    /// A frame of the series has its result: the line, then the next one or the end.
    fn ping_done(&mut self, now: Clock, mut p: Ping, ms: Option<u64>) {
        p.results.push(ms);
        let ms = ms.map_or("no answer".into(), |ms| format!("{ms} ms"));
        self.say(p.link, &format!("{}: {ms}\r", p.results.len()));
        if p.results.len() < COUNT {
            let p = self.send_ping(now, p);
            self.pings.push(p);
        } else {
            self.say(p.link, &p.summary());
            self.prompt(p.link);
        }
    }

    /// A frame has been heard: the answer to a ping? One without the information field sent
    /// says that it was too long for the station.
    pub(crate) fn ping_heard(&mut self, now: Clock, port: Port, f: &Frame) {
        if self.pings.is_empty() || f.kind() != FrameKind::TEST || f.cmd {
            return;
        }
        let here = f.via.iter().all(|d| d.repeated);
        let answers = |p: &Ping| {
            (p.port, p.to, p.my) == (port, f.src, f.dest) && (f.info.is_empty() || f.info == p.info)
        };
        if let Some(i) = self.pings.iter().position(answers).filter(|_| here) {
            let p = self.pings.remove(i);
            let ms = now.ms.saturating_sub(p.sent);
            self.ping_done(now, p, Some(ms));
        }
    }

    /// Gives up what has got no answer in time; when to look again.
    pub(crate) fn run_pings(&mut self, now: Clock) -> Option<u64> {
        // (a link set up again starts with a new session, which is no sysop's)
        let mut pings = std::mem::take(&mut self.pings);
        let ends = |p: &Ping| self.links.get(&p.link).is_none_or(|l| l.ending || l.ended);
        pings.retain(|p| self.is_sysop(p.link) && !ends(p));
        self.pings = pings;
        let due = |p: &mut Ping| p.until() <= now.ms;
        for p in self.pings.extract_if(.., due).collect::<Vec<_>>() {
            self.ping_done(now, p, None);
        }
        self.pings.iter().map(Ping::until).min()
    }

    /// A line of the sysop ends the series.
    pub(crate) fn end_ping(&mut self, link: LinkId) {
        if let Some(i) = self.pings.iter().position(|p| p.link == link) {
            let text = self.pings.remove(i).summary();
            self.say(link, &text);
        }
    }
}
