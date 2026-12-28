//! The stations that take no SABME (AX.25 2.2): what connects with `@V 2` have shown is kept by
//! port and path, so that the next connect starts with SABM and saves the frames nobody answers.
//! After [`KEPT`] it is tried again, the station may have another program by then.

use crate::ids::PortId;

use super::Core;

/// Seconds a station is taken for one without AX.25 2.2.
const KEPT: i64 = 30 * 24 * 3600;
/// Stations kept; beyond that the oldest go.
const MAX_STATIONS: usize = 1000;

/// A station that takes no SABME.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OldStation {
    /// The port ([`crate::PortInfo::node_id`]).
    pub port: String,
    /// The callsign and the digipeaters to it: one of them may be what takes no SABME.
    pub path: String,
    /// When that has shown (Unix time, seconds).
    pub since: i64,
}

#[derive(Default)]
pub(super) struct OldStations {
    list: Vec<OldStation>,
    /// When the first of them is to be tried again (Unix time).
    until: Option<i64>,
}

impl OldStations {
    pub(super) fn new(list: Vec<OldStation>) -> OldStations {
        let mut s = OldStations { list, until: None };
        s.set_until();
        s
    }

    fn set_until(&mut self) {
        self.until = self.list.iter().map(|s| s.since.saturating_add(KEPT)).min();
    }

    /// Those of the port at the time `now`.
    fn paths(&self, port: &str, now: i64) -> Vec<String> {
        // (a clock that was wrong: a time to come counts for nothing)
        let current = |s: &&OldStation| s.port == port && (0..KEPT).contains(&(now - s.since));
        self.list.iter().filter(current).map(|s| s.path.clone()).collect()
    }

    /// Whether the list has changed.
    fn learn(&mut self, port: &str, path: &str, takes: bool, now: i64) -> bool {
        let before = self.list.len();
        self.list.retain(|s| s.port != port || s.path != path);
        if !takes {
            if self.list.len() >= MAX_STATIONS {
                self.list.remove(0);
            }
            self.list.push(OldStation { port: port.into(), path: path.into(), since: now });
        }
        self.set_until();
        !takes || self.list.len() != before
    }

    /// Drops those to be tried again; whether there were any.
    fn expire(&mut self, now: i64) -> bool {
        if self.until.is_none_or(|t| t > now) {
            return false;
        }
        self.list.retain(|s| now - s.since < KEPT);
        self.set_until();
        true
    }
}

impl Core {
    /// Tells the engine of the port `pi` which stations take no SABME.
    pub(super) fn tell_old_stations(&mut self, pi: usize) {
        let now = self.now.utc.as_second();
        let p = &mut self.ports[pi];
        let Some(port) = p.info.as_ref().map(|i| i.node_id()) else { return };
        if let Some(f) = p.frame() {
            f.engine.set_old_stations(self.old_stations.paths(&port, now));
        }
    }

    /// A connect on the port `no` has shown whether the station takes SABME.
    pub(super) fn takes_sabme(&mut self, no: PortId, path: &str, takes: bool) {
        let Some(pi) = self.port_index(no) else { return };
        let Some(port) = self.ports[pi].info.as_ref().map(|i| i.node_id()) else { return };
        if self.old_stations.learn(&port, path, takes, self.now.utc.as_second()) {
            self.tell_old_stations(pi);
            self.ext.keep_old_stations(self.old_stations.list.clone());
        }
    }

    /// Lets the stations be tried again whose time is over.
    pub(super) fn run_old_stations(&mut self) {
        if self.old_stations.expire(self.now.utc.as_second()) {
            for pi in 0..self.ports.len() {
                self.tell_old_stations(pi);
            }
            self.ext.keep_old_stations(self.old_stations.list.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use ax25::{Frame, FrameKind};

    use super::*;
    use crate::api::{Command, Settings};
    use crate::port::LoopbackPort;
    use crate::testing::{TestCore, TestNet};
    use crate::{ChannelNo, MyCall, RequestId};

    /// Keeps the list as the program does in its file.
    #[derive(Default)]
    struct Keeps(Mutex<Vec<OldStation>>);

    impl crate::Extensions for Keeps {
        fn keep_old_stations(&self, stations: Vec<OldStation>) {
            *self.0.lock().unwrap() = stations;
        }

        fn kept_old_stations(&self) -> Vec<OldStation> {
            self.0.lock().unwrap().clone()
        }
    }

    fn core(net: &TestNet, call: &str, ext: Arc<Keeps>, port: LoopbackPort, v: u8) -> TestCore {
        let my_calls = vec![MyCall::new(call, &[0])];
        let settings = Settings { my_calls, ..Settings::default() };
        let c = net.core(settings, ext);
        let version = [ax25::Version::V20, ax25::Version::Accept, ax25::Version::Connect];
        let params =
            ax25::Params { version: Some(version[usize::from(v)]), ..ax25::Params::default() };
        c.send(c.devices().add_port(PortId(1), Box::new(port), params, Vec::new()));
        net.settle();
        c
    }

    /// Connects from `a` to DB0TST, ends the link again and returns how often a SABME and a SABM
    /// have gone out.
    fn connect(net: &TestNet, a: &TestCore, sent: &Receiver<Vec<u8>>) -> (usize, usize) {
        sent.try_iter().for_each(drop);
        a.send(Command::Connect {
            request: RequestId(1),
            channel: Some(ChannelNo::new(1).unwrap()),
            port: PortId(1),
            radio: None,
            my_call: "DG1FAZ".into(),
            path: "DB0TST".into(),
        });
        net.advance(Duration::from_secs(120));
        a.send(Command::Disconnect { channel: ChannelNo::new(1).unwrap() });
        net.advance(Duration::from_secs(60));
        let sent: Vec<_> = sent.try_iter().map(|f| Frame::decode(&f).unwrap().kind()).collect();
        let count = |kind| sent.iter().filter(|k| **k == kind).count();
        (count(FrameKind::SABME), count(FrameKind::SABM))
    }

    #[test]
    fn a_station_without_sabme_is_remembered() {
        let net = TestNet::new();
        let ext = Arc::new(Keeps::default());
        let (here, there, _) = LoopbackPort::pair("here", "there");
        let (tap, sent) = channel();
        let here = here.with_tap(tap);
        let (again, other) = (here.clone(), there.clone());
        let a = core(&net, "DG1FAZ", ext.clone(), here, 2);
        let b = core(&net, "DB0TST", Arc::default(), there, 0);
        assert_eq!(connect(&net, &a, &sent), (1, 1), "refused, then SABM");
        let kept = ext.0.lock().unwrap().clone();
        assert_eq!(kept.len(), 1);
        assert_eq!((kept[0].port.as_str(), kept[0].path.as_str()), ("LOOPhere", "DB0TST"));
        assert_eq!(connect(&net, &a, &sent), (0, 1));

        // after a restart as well
        a.send(Command::Shutdown { keep_links: false });
        net.settle();
        let a = core(&net, "DG1FAZ", ext.clone(), again.clone(), 2);
        assert_eq!(connect(&net, &a, &sent), (0, 1));

        // but not for ever
        a.send(Command::Shutdown { keep_links: false });
        net.settle();
        ext.0.lock().unwrap()[0].since -= KEPT;
        let a = core(&net, "DG1FAZ", ext.clone(), again.clone(), 2);
        assert_eq!(connect(&net, &a, &sent), (1, 1));
        assert_eq!(*ext.0.lock().unwrap()[0].path, *"DB0TST");

        // the station calls with SABME itself: at once
        b.send(Command::Shutdown { keep_links: false });
        net.settle();
        let b = core(&net, "DB0TST", Arc::default(), other, 2);
        b.send(Command::Connect {
            request: RequestId(1),
            channel: Some(ChannelNo::new(1).unwrap()),
            port: PortId(1),
            radio: None,
            my_call: "DB0TST".into(),
            path: "DG1FAZ".into(),
        });
        net.advance(Duration::from_secs(30));
        assert_eq!(*ext.0.lock().unwrap(), []);
        b.send(Command::Disconnect { channel: ChannelNo::new(1).unwrap() });
        net.advance(Duration::from_secs(60));
        assert_eq!(connect(&net, &a, &sent), (1, 0));
    }

    #[test]
    fn the_list_forgets() {
        let mut s = OldStations::default();
        assert!(s.learn("A", "DB0TST", false, 1000) && s.learn("A", "DB0XYZ", false, 2000));
        assert!(!s.learn("A", "DB0AAA", true, 2000), "known to take it anyway");
        assert_eq!(s.paths("A", 2000), ["DB0TST", "DB0XYZ"]);
        assert!(s.paths("B", 2000).is_empty(), "another port");
        assert!(s.paths("A", 500).is_empty(), "the clock was wrong");
        assert!(!s.expire(KEPT + 999) && s.expire(KEPT + 1000));
        assert_eq!(s.paths("A", KEPT + 1000), ["DB0XYZ"]);
        assert!(s.learn("A", "DB0XYZ", true, 3000));
        assert_eq!((s.list.len(), s.until), (0, None));
        for n in 0..=MAX_STATIONS as i64 {
            s.learn("A", &n.to_string(), false, n);
        }
        assert_eq!((s.list.len(), s.list[0].path.as_str()), (MAX_STATIONS, "1"));
    }
}
