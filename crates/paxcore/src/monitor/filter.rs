//! Which stations' frames the monitor shows: those of a list of callsigns
//! ([`crate::Settings::monitor_calls`]).

use devices::hostmode::MonitorFrame;

use crate::link::Monitored;

/// Whether `list` has the source, the destination or a digipeater of the frame; an empty list
/// has all. An entry without an SSID stands for all of them ("DG1FAZ-0": the one without), `*`
/// for any characters ("DB0*").
pub(crate) fn shows(list: &str, m: &Monitored) -> bool {
    if entries(list).next().is_none() {
        return true;
    }
    let has = |call: &str| entries(list).any(|e| matches(e, call));
    match m {
        Monitored::Frame { frame: f, .. } => {
            let digis = f.via.iter().map(|d| &d.call);
            [&f.src, &f.dest].into_iter().chain(digis).any(|c| has(&c.to_string()))
        }
        Monitored::Device(MonitorFrame { src, dest, digis, .. }) => {
            let digis = digis.split_whitespace().map(|d| d.trim_end_matches('*'));
            [src.as_str(), dest].into_iter().chain(digis).any(has)
        }
    }
}

/// Whether the list of callsigns `list` has `call` ("DG1FAZ-7"), as the filter of the monitor
/// reads it; an empty one has none.
pub fn lists_call(list: &str, call: &str) -> bool {
    entries(list).any(|e| matches(e, call))
}

fn entries(list: &str) -> impl Iterator<Item = &str> {
    list.split([' ', ',', ';']).filter(|e| !e.is_empty())
}

/// Whether `call` ("DG1FAZ-7") is one of the entry `e`.
fn matches(e: &str, call: &str) -> bool {
    let (base, ssid) = call.split_once('-').unwrap_or((call, "0"));
    match e.split_once('-') {
        Some((b, s)) => glob(b.as_bytes(), base.as_bytes()) && glob(s.as_bytes(), ssid.as_bytes()),
        None => glob(e.as_bytes(), base.as_bytes()),
    }
}

/// Whether `s` is `pattern` with any characters for each `*`, in upper or lower case.
fn glob(pattern: &[u8], s: &[u8]) -> bool {
    match pattern {
        [] => s.is_empty(),
        [b'*', b'*', ..] => glob(&pattern[1..], s),
        [b'*', rest @ ..] => (0..=s.len()).any(|i| glob(rest, &s[i..])),
        [c, rest @ ..] => {
            s.split_first().is_some_and(|(b, s)| c.eq_ignore_ascii_case(b) && glob(rest, s))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ax25::{Callsign, Digi, Frame};

    #[test]
    fn entries_of_the_list() {
        for (entry, call, is) in [
            ("DG1FAZ", "DG1FAZ", true),
            ("dg1faz", "DG1FAZ-7", true),
            ("DG1FAZ-7", "DG1FAZ-7", true),
            ("DG1FAZ-7", "DG1FAZ", false),
            ("DG1FAZ-0", "DG1FAZ", true),
            ("DG1FAZ-0", "DG1FAZ-7", false),
            ("DG1FAZ-*", "DG1FAZ-15", true),
            ("DB0*", "DB0ABC-8", true),
            ("DB0*", "DG1FAZ", false),
            ("*FA*", "DG1FAZ", true),
            ("*-8", "DB0ABC-8", true),
            ("DG1FA", "DG1FAZ", false),
            ("********************************A", "DG1FAZ", false),
        ] {
            assert_eq!(matches(entry, call), is, "{entry} {call}");
        }
    }

    #[test]
    fn frames_of_the_list() {
        let call = |s: &str| Callsign::parse(s).unwrap();
        let frame = Frame {
            src: call("DG1FAZ-1"),
            dest: call("DB0ABC"),
            via: vec![Digi { call: call("DB0XY"), repeated: true }],
            ..Frame::default()
        };
        let device = MonitorFrame {
            src: "DG1FAZ-1".into(),
            dest: "DB0ABC".into(),
            digis: "DB0XY*".into(),
            ..MonitorFrame::default()
        };
        let frames = [Monitored::Frame { frame, sent: false }, Monitored::Device(device)];
        for m in &frames {
            for list in ["", " , ", "DG1FAZ", "XX1XX, DB0ABC", "XX1XX;DB0XY"] {
                assert!(shows(list, m), "{list}");
            }
            assert!(!shows("DG1FAZ-2 DB0QQ", m));
        }
    }
}
