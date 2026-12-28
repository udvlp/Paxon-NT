//! The stations heard on the ports ([`crate::Command::Heard`], `//mheard`), whatever the
//! monitor shows of their frames. A device with a layer 2 of its own reports only what the
//! monitor's settings ask it for.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::api::{HeardFrame, HeardSignal, HeardStation};
use crate::clock::Now;
use crate::ids::PortId;
use ax25::Callsign;
use devices::hostmode::MonitorFrame;
use jiff::civil::DateTime;

/// The stations kept; the one not heard for the longest time goes first.
pub const MAX_HEARD: usize = 100;
/// A station heard itself counts as heard directly for this long, also when a digipeater
/// repeats what it sends.
const DIRECT: Duration = Duration::from_secs(600);

/// A station on one radio channel.
#[derive(Debug)]
struct Entry {
    call: Callsign,
    port: PortId,
    radio: u8,
    at: Instant,
    wall: DateTime,
    first: DateTime,
    /// When it was heard itself last, not through a digipeater.
    direct: Option<Instant>,
    /// The digipeaters it came through, in their order; empty: heard directly.
    via: Vec<String>,
    frames: u32,
    signal: Option<HeardSignal>,
}

#[derive(Debug, Default)]
struct List {
    entries: Vec<Entry>,
    revision: u32,
}

/// The list; its copies share it (the core writes it, `//mheard` reads it).
#[derive(Clone, Debug, Default)]
pub struct HeardList(Arc<Mutex<List>>);

/// A line of `//mheard`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastHeard {
    pub call: String,
    /// The core's local time.
    pub at: DateTime,
    pub via: Vec<String>,
}

/// Whether a digipeater repeated under a name for many (APRS: `WIDE1-1`), not its own call.
fn is_alias(call: &Callsign) -> bool {
    let call = call.to_string();
    call == "RELAY" || call.starts_with("WIDE") || call.starts_with("TRACE")
}

impl HeardList {
    /// An empty list. Its revision starts at the time, so that a client does not take the list
    /// of a core started anew for the one it has.
    pub(crate) fn new(now: Now) -> HeardList {
        let revision = now.utc.as_second() as u32;
        HeardList(Arc::new(Mutex::new(List { entries: Vec::new(), revision })))
    }

    fn list(&self) -> MutexGuard<'_, List> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Changes with every change of the list.
    pub(crate) fn revision(&self) -> u32 {
        self.list().revision
    }

    /// A frame of `src` heard on `port`, repeated by `repeated` in this order: `src` was heard,
    /// and the last digipeater. `own`: the own calls, which are not listed.
    pub(crate) fn frame(
        &self,
        port: PortId,
        radio: u8,
        src: Callsign,
        repeated: &[Callsign],
        own: &[String],
        now: Now,
    ) {
        let named: Vec<Callsign> = repeated.iter().filter(|d| !is_alias(d)).copied().collect();
        let via = if named.is_empty() { repeated } else { &named };
        let mut list = self.list();
        let mut heard = |call: Callsign, via: &[Callsign]| {
            if call.is_valid() && !own.contains(&call.to_string()) {
                list.heard(port, radio, call, via, now);
            }
        };
        heard(src, via);
        if let Some(&digi) = named.last() {
            heard(digi, &[]);
        }
    }

    /// The same for a frame a device with a layer 2 of its own reports.
    pub(crate) fn device_frame(&self, port: PortId, m: &MonitorFrame, own: &[String], now: Now) {
        let Some(src) = Callsign::parse(&m.src) else { return };
        let digis: Vec<&str> = m.digis.split_whitespace().collect();
        let count = digis.iter().rposition(|d| d.ends_with('*')).map_or(0, |i| i + 1);
        let repeated: Vec<Callsign> = digis[..count]
            .iter()
            .filter_map(|d| Callsign::parse(d.trim_end_matches('*')))
            .collect();
        self.frame(port, m.port, src, &repeated, own, now);
    }

    /// How the last frame came in at the modem of `port`.
    pub(crate) fn signal(&self, port: PortId, last: &HeardFrame) {
        let Some(call) = Callsign::parse(&last.from) else { return };
        let mut list = self.list();
        let signal = Some(HeardSignal { level: last.level, quality: last.quality });
        if let Some(e) =
            list.entries.iter_mut().find(|e| e.port == port && e.call == call && e.via.is_empty())
            && e.signal != signal
        {
            e.signal = signal;
            list.revision = list.revision.wrapping_add(1);
        }
    }

    /// A port that is gone takes its stations along.
    pub(crate) fn remove_port(&self, port: PortId) {
        let mut list = self.list();
        let count = list.entries.len();
        list.entries.retain(|e| e.port != port);
        if list.entries.len() != count {
            list.revision = list.revision.wrapping_add(1);
        }
    }

    /// All stations, the one heard last first.
    pub(crate) fn stations(&self, now: Instant) -> Vec<HeardStation> {
        let list = self.list();
        (list.entries.iter().rev())
            .map(|e| HeardStation {
                call: e.call.to_string(),
                port: e.port,
                radio: e.radio,
                ago: now.saturating_duration_since(e.at).as_secs().try_into().unwrap_or(u32::MAX),
                via: e.via.clone(),
                frames: e.frames,
                signal: e.signal,
            })
            .collect()
    }

    /// The `count` stations heard last on `port` (`radio`: on this radio port of it), the last
    /// one first: the call, when it was heard first and last.
    pub(crate) fn on(
        &self,
        port: PortId,
        radio: Option<u8>,
        count: usize,
    ) -> Vec<(String, DateTime, DateTime)> {
        let list = self.list();
        let here = |e: &&Entry| e.port == port && radio.is_none_or(|r| r == e.radio);
        let last = list.entries.iter().rev().filter(here).take(count);
        last.map(|e| (e.call.to_string(), e.first, e.wall)).collect()
    }

    /// How many stations were heard on `port` in the last `secs` seconds.
    pub(crate) fn count(&self, port: PortId, secs: u64, now: Instant) -> usize {
        let list = self.list();
        let since = |e: &Entry| now.saturating_duration_since(e.at).as_secs();
        list.entries.iter().filter(|e| e.port == port && since(e) <= secs).count()
    }

    /// The `count` stations heard last, each once, the last one first.
    pub fn last(&self, count: usize) -> Vec<LastHeard> {
        let list = self.list();
        let mut out: Vec<LastHeard> = Vec::new();
        for e in list.entries.iter().rev() {
            let call = e.call.to_string();
            if out.len() == count {
                break;
            }
            if !out.iter().any(|l| l.call == call) {
                out.push(LastHeard { call, at: e.wall, via: e.via.clone() });
            }
        }
        out
    }
}

impl List {
    /// The entries are in the order they were heard, the last one at the end.
    fn heard(&mut self, port: PortId, radio: u8, call: Callsign, via: &[Callsign], now: Now) {
        let at =
            self.entries.iter().position(|e| e.call == call && e.port == port && e.radio == radio);
        let mut e = match at {
            Some(i) => self.entries.remove(i),
            None => Entry {
                call,
                port,
                radio,
                at: now.at,
                wall: now.wall,
                first: now.wall,
                direct: None,
                via: Vec::new(),
                frames: 0,
                signal: None,
            },
        };
        e.at = now.at;
        e.wall = now.wall;
        e.frames = e.frames.saturating_add(1);
        if via.is_empty() {
            e.direct = Some(now.at);
            e.via.clear();
        } else if e.direct.is_none_or(|t| now.at.saturating_duration_since(t) >= DIRECT) {
            e.via = via.iter().map(Callsign::to_string).collect();
            e.signal = None;
        }
        self.entries.push(e);
        if self.entries.len() > MAX_HEARD {
            self.entries.remove(0);
        }
        self.revision = self.revision.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORT: PortId = PortId(1);

    fn at(start: Now, secs: u64) -> Now {
        start.after(Duration::from_secs(secs))
    }

    fn calls(s: &[&str]) -> Vec<Callsign> {
        s.iter().map(|c| Callsign::parse(c).unwrap()).collect()
    }

    fn hear(l: &HeardList, now: Now, src: &str, via: &[&str]) {
        l.frame(PORT, 0, calls(&[src])[0], &calls(via), &["DG1FAZ".into()], now);
    }

    /// "CALL via DIGI DIGI x frames", the last one first.
    fn shown(l: &HeardList, now: Now) -> Vec<String> {
        l.stations(now.at)
            .iter()
            .map(|s| format!("{} [{}] {} {}s", s.call, s.via.join(" "), s.frames, s.ago))
            .collect()
    }

    #[test]
    fn the_sender_and_the_last_digipeater_are_heard() {
        let t = Now::system();
        let l = HeardList::new(t);
        hear(&l, t, "DB0ABC", &[]);
        hear(&l, at(t, 5), "DL1ABC-7", &["DB0XY", "DB0ABC"]);
        assert_eq!(shown(&l, at(t, 8)), ["DB0ABC [] 2 3s", "DL1ABC-7 [DB0XY DB0ABC] 1 3s"]);
        // an own frame repeated: only the digipeater was heard
        hear(&l, at(t, 9), "DG1FAZ", &["DB0XY"]);
        assert_eq!(shown(&l, at(t, 9))[0], "DB0XY [] 1 0s");
        assert_eq!(l.stations(t.at).len(), 3);
    }

    /// The names many digipeaters repeat under are no stations; the one that set its call
    /// before was heard.
    #[test]
    fn aliases_of_aprs_are_no_stations() {
        let t = Now::system();
        let l = HeardList::new(t);
        hear(&l, t, "DL1ABC-9", &["DB0XY", "WIDE1"]);
        assert_eq!(shown(&l, t), ["DB0XY [] 1 0s", "DL1ABC-9 [DB0XY] 1 0s"]);
        let l = HeardList::new(t);
        hear(&l, t, "DL1ABC-9", &["WIDE1-1"]);
        assert_eq!(shown(&l, t), ["DL1ABC-9 [WIDE1-1] 1 0s"]);
    }

    /// A station heard itself stays so while a digipeater repeats it, for ten minutes.
    #[test]
    fn directly_heard_before_repeated() {
        let t = Now::system();
        let l = HeardList::new(t);
        hear(&l, t, "DL1ABC", &[]);
        let frame =
            HeardFrame { from: "DL1ABC".into(), level: -9, quality: 87, ..HeardFrame::default() };
        l.signal(PORT, &frame);
        hear(&l, at(t, 1), "DL1ABC", &["DB0XY"]);
        let s = |now: Now| l.stations(now.at).into_iter().find(|s| s.call == "DL1ABC").unwrap();
        let first = s(at(t, 1));
        assert!(first.via.is_empty() && first.frames == 2);
        assert_eq!(first.signal, Some(HeardSignal { level: -9, quality: 87 }));
        hear(&l, at(t, 601), "DL1ABC", &["DB0XY"]);
        let later = s(at(t, 601));
        assert_eq!((later.via, later.signal), (vec!["DB0XY".to_string()], None));
    }

    #[test]
    fn each_radio_channel_has_its_own_entry() {
        let t = Now::system();
        let l = HeardList::new(t);
        let m = |port, digis: &str| MonitorFrame {
            port,
            src: "DL1ABC".into(),
            digis: digis.into(),
            ..MonitorFrame::default()
        };
        l.device_frame(PORT, &m(0, "DB0XY* DB0ABC"), &[], t);
        l.device_frame(PORT, &m(1, "DB0XY DB0ABC"), &[], at(t, 1));
        let s = l.stations(t.at);
        let got: Vec<_> = s.iter().map(|s| (s.call.as_str(), s.radio, s.via.len())).collect();
        assert_eq!(got, [("DL1ABC", 1, 0), ("DB0XY", 0, 0), ("DL1ABC", 0, 1)]);
        // //mheard names each once
        let last: Vec<_> = l.last(10).into_iter().map(|h| h.call).collect();
        assert_eq!(last, ["DL1ABC", "DB0XY"]);
        assert_eq!(l.last(1).len(), 1);
        let before = l.revision();
        l.remove_port(PortId(7));
        assert_eq!(l.revision(), before);
        l.remove_port(PORT);
        assert!(l.stations(t.at).is_empty() && l.revision() != before);
    }

    #[test]
    fn the_oldest_goes_when_the_list_is_full() {
        let t = Now::system();
        let l = HeardList::new(t);
        for n in 0..=MAX_HEARD {
            hear(&l, at(t, n as u64), &format!("DL{}A", n + 100), &[]);
        }
        let s = l.stations(t.at);
        assert_eq!(s.len(), MAX_HEARD);
        assert_eq!((s[0].call.as_str(), s[MAX_HEARD - 1].call.as_str()), ("DL200A", "DL101A"));
    }
}
