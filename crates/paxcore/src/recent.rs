//! The last frames of the radio channels for a recording ([`crate::Command::Frames`]): kept
//! only while a client asks for them, and only until all of them have had the time to.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use ax25::{Callsign, Control, Digi, Frame, Supervisory, Unnumbered};
use devices::hostmode::{FrameType, MonitorFrame};

use crate::api::RecordedFrame;
use crate::clock::Now;
use crate::ids::PortId;
use crate::link::Monitored;

/// Frames kept: a client that asks each second misses none on the channels there are.
const MAX_FRAMES: usize = 2000;
/// Without a question for so long nobody records.
const ASKED: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(crate) struct RecentFrames {
    asked: Option<Instant>,
    /// The number of the last frame; the first one has 1.
    last: u32,
    frames: VecDeque<RecordedFrame>,
}

impl RecentFrames {
    /// A monitored frame of `port`.
    pub(crate) fn take(&mut self, port: PortId, m: &Monitored, now: Now) {
        if self.asked.is_none_or(|t| now.at.saturating_duration_since(t) > ASKED) {
            self.asked = None;
            self.frames.clear();
            return;
        }
        let (radio, sent, data) = match m {
            Monitored::Frame { frame, sent } => (0, *sent, Some(frame.encode())),
            Monitored::Device(m) => (m.port, m.sent, device_frame(m).map(|f| f.encode())),
        };
        let Some(data) = data else { return };
        if self.frames.len() == MAX_FRAMES {
            self.frames.pop_front();
        }
        self.last = self.last.wrapping_add(1);
        let at = now.utc.as_millisecond();
        self.frames.push_back(RecordedFrame { port, radio, sent, at, data });
    }

    /// The number of the last frame and the frames after number `after` (None: none, the client
    /// begins). A number not reached yet is one of a core before this one: all.
    pub(crate) fn since(&mut self, after: Option<u32>, now: Instant) -> (u32, Vec<RecordedFrame>) {
        self.asked = Some(now);
        let count = match after {
            None => 0,
            Some(n) if n > self.last => self.frames.len(),
            Some(n) => self.frames.len().min((self.last - n) as usize),
        };
        (self.last, self.frames.range(self.frames.len() - count..).cloned().collect())
    }
}

/// The frame a device with a layer 2 of its own has reported, put together again; None: no
/// callsigns.
fn device_frame(m: &MonitorFrame) -> Option<Frame> {
    let digis: Vec<&str> = m.digis.split_whitespace().collect();
    // (the star may be after the last one that has repeated the frame only)
    let repeated = digis.iter().rposition(|d| d.ends_with('*')).map_or(0, |i| i + 1);
    let via = digis.iter().enumerate().map(|(i, d)| {
        let call = Callsign::parse(d.trim_end_matches('*'))?;
        Some(Digi { call, repeated: i < repeated })
    });
    let (nr, ns) = (m.rx_seq, m.tx_seq);
    let s = |kind| Control::S { kind, nr };
    let control = match m.kind {
        FrameType::I => Control::I { ns, nr },
        FrameType::Rr => s(Supervisory::Rr),
        FrameType::Rnr => s(Supervisory::Rnr),
        FrameType::Rej => s(Supervisory::Rej),
        FrameType::Srej => s(Supervisory::Srej),
        FrameType::Sabm => Control::U(Unnumbered::Sabm),
        FrameType::Sabme => Control::U(Unnumbered::Sabme),
        FrameType::Disc => Control::U(Unnumbered::Disc),
        FrameType::Dm => Control::U(Unnumbered::Dm),
        FrameType::Ua => Control::U(Unnumbered::Ua),
        FrameType::Frmr => Control::U(Unnumbered::Frmr),
        FrameType::Ui => Control::U(Unnumbered::Ui),
        FrameType::Xid => Control::U(Unnumbered::Xid),
        FrameType::Test => Control::U(Unnumbered::Test),
    };
    Some(Frame {
        dest: Callsign::parse(&m.dest)?,
        src: Callsign::parse(&m.src)?,
        via: via.collect::<Option<_>>()?,
        control,
        cmd: m.command,
        pf: m.poll_final,
        v2: true,
        dama: m.dama,
        // (not told by every TNC for a UI frame)
        pid: if m.pid == 0 { ax25::PID_TEXT } else { m.pid },
        info: m.text.clone(),
        ..Frame::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui(n: u8) -> Monitored {
        let frame = Frame {
            dest: Callsign::parse("CQ").unwrap(),
            src: Callsign::parse("DG1FAZ").unwrap(),
            control: Control::U(Unnumbered::Ui),
            pid: ax25::PID_TEXT,
            info: vec![n],
            ..Frame::default()
        };
        Monitored::Frame { frame, sent: n == 2 }
    }

    /// The last byte of each frame: its number in the test.
    fn numbers((last, frames): (u32, Vec<RecordedFrame>)) -> (u32, Vec<u8>) {
        (last, frames.iter().map(|f| *f.data.last().unwrap()).collect())
    }

    #[test]
    fn frames_go_to_who_asks() {
        let now = Now::system();
        let later = |s| now.after(Duration::from_secs(s));
        let mut r = RecentFrames::default();
        r.take(PortId(0), &ui(1), now);
        assert_eq!(numbers(r.since(Some(0), now.at)), (0, vec![]));
        r.take(PortId(3), &ui(2), now);
        r.take(PortId(3), &ui(3), later(1));
        let (last, frames) = r.since(Some(0), later(1).at);
        assert_eq!((last, frames.len()), (2, 2));
        assert!(frames[0].sent && !frames[1].sent && frames[0].port == PortId(3));
        assert_eq!(frames[1].at - frames[0].at, 1000);
        assert_eq!(Frame::decode(&frames[0].data).unwrap().info, [2]);
        // each client goes on from its number, one that begins has none before
        assert_eq!(numbers(r.since(Some(1), later(1).at)), (2, vec![3]));
        assert_eq!(numbers(r.since(Some(2), later(1).at)), (2, vec![]));
        assert_eq!(numbers(r.since(None, later(1).at)), (2, vec![]));
        // the number of another core
        assert_eq!(numbers(r.since(Some(90), later(1).at)), (2, vec![2, 3]));
        // nobody asks: nothing is kept
        r.take(PortId(3), &ui(4), later(62));
        assert!(r.frames.is_empty());
        // the oldest go when there are too many
        r.since(None, now.at);
        (0..MAX_FRAMES + 5).for_each(|n| r.take(PortId(0), &ui(n as u8), now));
        let (last, frames) = r.since(Some(2), now.at);
        assert_eq!((last as usize, frames.len()), (2 + MAX_FRAMES + 5, MAX_FRAMES));
        assert_eq!(*frames[0].data.last().unwrap(), 5);
    }

    #[test]
    fn a_frame_of_a_tnc_is_put_together() {
        let mut m = MonitorFrame {
            port: 2,
            src: "DG1FAZ-1".into(),
            dest: "DB0ABC".into(),
            digis: "DB0XY DB0ZZ-2* DB0QQ".into(),
            pid: 0xCF,
            kind: FrameType::I,
            rx_seq: 3,
            tx_seq: 4,
            command: true,
            poll_final: true,
            text: b"abc".to_vec(),
            ..MonitorFrame::default()
        };
        let f = Frame::decode(&device_frame(&m).unwrap().encode()).unwrap();
        assert_eq!((f.src.to_string(), f.dest.to_string()), ("DG1FAZ-1".into(), "DB0ABC".into()));
        assert_eq!(ax25::via_to_string(&f.via, false), "DB0XY DB0ZZ-2 DB0QQ");
        assert_eq!(f.via.iter().map(|d| d.repeated).collect::<Vec<_>>(), [true, true, false]);
        assert_eq!(f.control, Control::I { ns: 4, nr: 3 });
        assert_eq!((f.cmd, f.pf, f.pid, f.info.as_slice()), (true, true, 0xCF, &b"abc"[..]));
        m.src = "?".into();
        assert!(device_frame(&m).is_none());
    }
}
