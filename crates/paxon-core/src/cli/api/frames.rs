//! The frames of the radio channels for scripts and agents (`monitor`).

use std::time::Instant;

use ax25::{Frame, FrameKind};
use paxcore::monitor::{layer3, lists_call, looks_binary};
use paxcore::{PortId, RecordedFrame};
use serde_json::{Value, json};

use super::text;

/// Frames that are looked for, and waited for.
pub(super) struct Frames {
    calls: String,
    port: Option<PortId>,
    /// The number of the last frame looked at.
    pub(super) after: Option<u32>,
    most: usize,
    pub(super) over: Instant,
    found: Vec<Value>,
}

impl Frames {
    pub(super) fn new(
        calls: String,
        port: Option<PortId>,
        after: Option<u32>,
        most: usize,
        over: Instant,
    ) -> Frames {
        Frames { calls, port, after, most, over, found: Vec::new() }
    }

    /// Takes the frames of an answer, the last one with the number `last`; `port` names a port.
    /// Whether there are some to tell.
    pub(super) fn take(
        &mut self,
        last: u32,
        frames: &[RecordedFrame],
        port: impl Fn(PortId) -> Value,
    ) -> bool {
        let first = last.wrapping_sub(frames.len() as u32).wrapping_add(1);
        let mut found: Vec<(u32, Value)> = (frames.iter().enumerate())
            .filter(|(_, f)| self.port.is_none_or(|p| p == f.port))
            .filter_map(|(i, f)| {
                let frame = Frame::decode(&f.data).filter(|f| self.wants(f))?;
                Some((first.wrapping_add(i as u32), shown(f, &frame, port(f.port))))
            })
            .collect();
        let mut next = last;
        if self.after.is_none() {
            // to begin with the newest ones
            found.drain(..found.len().saturating_sub(self.most));
        } else if found.len() > self.most {
            found.truncate(self.most);
            next = found.last().map_or(last, |(n, _)| *n);
        }
        self.after = Some(next);
        self.found.extend(found.into_iter().map(|(_, v)| v));
        !self.found.is_empty()
    }

    pub(super) fn answer(&mut self) -> Value {
        json!({
            "frames": std::mem::take(&mut self.found),
            "next": self.after.unwrap_or(0).to_string(),
        })
    }

    fn wants(&self, f: &Frame) -> bool {
        let calls = [&f.src, &f.dest].into_iter().chain(f.via.iter().map(|d| &d.call));
        self.calls.trim().is_empty()
            || calls.into_iter().any(|c| lists_call(&self.calls, &c.to_string()))
    }
}

/// A frame with what is to be read of it.
fn shown(r: &RecordedFrame, f: &Frame, port: Value) -> Value {
    let kind = f.kind();
    let time = jiff::Timestamp::from_millisecond(r.at).map(|t| format!("{t:.3}"));
    let mut v = json!({
        "time": time.unwrap_or_default(),
        "port": port,
        "radio": r.radio,
        "sent": r.sent,
        "from": f.src.to_string(),
        "to": f.dest.to_string(),
        "via": ax25::via_to_string(&f.via, true),
        "type": format!("{kind:?}"),
        "command": f.cmd,
        "poll": f.pf,
    });
    for (name, number) in [("nr", f.nr()), ("ns", f.ns())] {
        if let Some(n) = number {
            v[name] = n.into();
        }
    }
    if matches!(kind, FrameKind::I | FrameKind::UI) {
        v["pid"] = layer3::pid_name(f.pid).into();
        v["bytes"] = f.info.len().into();
        let read = if looks_binary(f.pid, &f.info) {
            layer3::describe(f.pid, kind == FrameKind::UI, &f.info, false)
        } else {
            Some(f.info.clone())
        };
        if let Some(read) = read.filter(|r| !r.is_empty()) {
            v["text"] = text::plain(&paxcore::text::decode_for_console(&read)).into();
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use ax25::{Callsign, Control, Unnumbered};

    fn frame(from: &str, text: &str) -> RecordedFrame {
        let f = Frame {
            src: Callsign::parse(from).unwrap(),
            dest: Callsign::parse("BEACON").unwrap(),
            control: Control::U(Unnumbered::Ui),
            pid: ax25::PID_TEXT,
            v2: true,
            info: text.as_bytes().to_vec(),
            ..Frame::default()
        };
        RecordedFrame { port: PortId(0), radio: 0, sent: false, at: 1500, data: f.encode() }
    }

    fn texts(v: &Value) -> Vec<&str> {
        v["frames"].as_array().unwrap().iter().map(|f| f["text"].as_str().unwrap()).collect()
    }

    #[test]
    fn frames_are_filtered_and_numbered() {
        let heard = [frame("DL1ABC", "a"), frame("DB0XYZ-7", "b\u{1b}\rc"), frame("DL1ABC", "d")];
        let now = Instant::now();
        // the newest ones first of all
        let mut f = Frames::new(String::new(), None, None, 2, now);
        assert!(f.take(12, &heard, |_| 1.into()));
        let v = f.answer();
        assert_eq!((texts(&v), &v["next"]), (vec!["b\nc", "d"], &"12".into()));
        assert_eq!(v["frames"][0]["from"], "DB0XYZ-7");
        assert_eq!(v["frames"][0]["time"], "1970-01-01T00:00:01.500Z");
        assert_eq!(v["frames"][0]["type"], "UI");
        // then the ones after it, none left out
        let mut f = Frames::new(String::new(), None, Some(9), 2, now);
        assert!(f.take(12, &heard, |_| 1.into()));
        let v = f.answer();
        assert_eq!((texts(&v), &v["next"]), (vec!["a", "b\nc"], &"11".into()));
        // only some stations, or ports
        let mut f = Frames::new("db0*".into(), None, Some(9), 9, now);
        assert!(f.take(12, &heard, |_| 1.into()));
        let v = f.answer();
        assert_eq!((texts(&v), &v["next"]), (vec!["b\nc"], &"12".into()));
        let mut f = Frames::new(String::new(), Some(PortId(3)), None, 9, now);
        assert!(!f.take(12, &heard, |_| 1.into()));
        assert_eq!(f.after, Some(12));
    }
}
