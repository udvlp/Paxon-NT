//! A FlexNet kernel in memory, for the helper's `--fake` mode: tests run the whole pipe path
//! without FlexNet installed.
//!
//! Behaviour: two channels (0 "AFSK 1200", 3 "FSK 9600"); a connect is answered at once; text
//! sent on a link comes back as received text (echo); the monitor shows the UI frames sent.
//! A UI frame to certain destinations drives the fake (tests only):
//! - `SABM`: a station (the UI text as call) asks the sender's call for a connect;
//! - `CRASH`: the process ends at once with exit code 3 (a crashing helper).

use std::collections::{HashMap, VecDeque};

use crate::{FramePath, Kernel, KernelMonitor, STATE_RX_TEXT, cmd, latin1, stat};

/// Exit code of the `CRASH` hook.
pub const CRASH_EXIT_CODE: i32 = 3;

#[derive(Debug, Default)]
pub struct FakeKernel {
    states: HashMap<u16, u16>,
    paths: HashMap<u16, FramePath>,
    rx: HashMap<u16, VecDeque<Vec<u8>>>,
    sabm: HashMap<String, u16>,
    next_qso: u16,
    monitor_on: bool,
    monitor: VecDeque<KernelMonitor>,
    exited: bool,
}

impl FakeKernel {
    fn new_qso(&mut self, path: FramePath, state: u16) -> u16 {
        self.next_qso += 1;
        let q = self.next_qso;
        self.paths.insert(q, path);
        self.states.insert(q, state);
        q
    }

    fn remove(&mut self, qso: u16) {
        self.states.remove(&qso);
        self.paths.remove(&qso);
        self.rx.remove(&qso);
        self.sabm.retain(|_, q| *q != qso);
    }

    /// `ax_exit` was called.
    pub fn exited(&self) -> bool {
        self.exited
    }
}

impl Kernel for FakeKernel {
    type Frame = FramePath;

    fn version(&mut self) -> String {
        "3.3h (Fake)".to_string()
    }

    fn digi(&self) -> bool {
        false
    }

    fn channels(&mut self) -> Vec<(u8, String)> {
        vec![(0, "AFSK 1200".to_string()), (3, "FSK 9600".to_string())]
    }

    fn cmd(&mut self, func: u8, qso: u16) {
        match func {
            cmd::SABM_RESP => {
                self.sabm.retain(|_, q| *q != qso);
                if let Some(s) = self.states.get_mut(&qso) {
                    *s = 5;
                }
            }
            cmd::SABM_DM | cmd::KILL_QSO => self.remove(qso),
            cmd::STOP_QSO | cmd::CANCEL_QSO => {
                if let Some(s) = self.states.get_mut(&qso) {
                    *s = 1;
                }
            }
            _ => {}
        }
    }

    fn stat(&mut self, func: u8, qso: u16) -> u16 {
        match func {
            stat::STATE => {
                let st = self.states.get(&qso).copied().unwrap_or(0);
                let rx = self.rx.get(&qso).is_some_and(|q| !q.is_empty());
                st | if rx { STATE_RX_TEXT } else { 0 }
            }
            stat::MAX_FRAME => 7,
            stat::FRACK => 3,
            _ => 0,
        }
    }

    fn frame_path(&mut self, qso: u16) -> Option<FramePath> {
        self.paths.get(&qso).cloned()
    }

    fn get_i(&mut self, qso: u16) -> Option<Vec<u8>> {
        self.rx.get_mut(&qso)?.pop_front()
    }

    fn ialloc(&mut self, qso: u16, _len: usize) -> bool {
        self.states.get(&qso).is_some_and(|&s| s >= 5)
    }

    fn send_frame(&mut self, qso: u16, data: &[u8]) {
        self.rx.entry(qso).or_default().push_back(data.to_vec());
    }

    fn get_sabm(&mut self, call: &str) -> u16 {
        self.sabm.get(call).copied().unwrap_or(0)
    }

    fn send_ui(&mut self, src: &str, dest: &str, text: &[u8]) -> bool {
        let (to, port) = dest.split_once(' ').unwrap_or((dest, "0"));
        match to {
            "CRASH" => std::process::exit(CRASH_EXIT_CODE),
            "SABM" => {
                let path =
                    FramePath { src: src.to_string(), dest: latin1(text), digis: String::new() };
                let q = self.new_qso(path, 2);
                self.sabm.insert(src.to_string(), q);
            }
            _ => {}
        }
        if self.monitor_on {
            self.monitor.push_back(KernelMonitor {
                frame_type: 10,
                src: src.to_string(),
                dest: to.to_string(),
                pid: 0xF0,
                cmd: true,
                tx: true,
                port: port.trim().parse().unwrap_or(0),
                text: text.to_vec(),
                ..Default::default()
            });
        }
        true
    }

    fn build_frame(&mut self, src: &str, path: &str, _port: u8) -> (FramePath, FramePath) {
        let path = path.trim();
        let (dest, digis) = path.split_once(' ').unwrap_or((path, ""));
        let fp = FramePath {
            src: src.to_string(),
            dest: dest.to_string(),
            digis: digis.trim().to_string(),
        };
        (fp.clone(), fp)
    }

    fn qso_of(&mut self, frame: &mut FramePath) -> u16 {
        self.paths
            .iter()
            .find(|(q, p)| **p == *frame && self.states.get(q).is_some_and(|&s| s >= 2))
            .map_or(0, |(q, _)| *q)
    }

    fn connect(&mut self, frame: &mut FramePath) -> u16 {
        self.new_qso(frame.clone(), 5)
    }

    fn set_monitor(&mut self, on: bool) {
        self.monitor_on = on;
    }

    fn monitor_active(&mut self) -> bool {
        self.monitor_on
    }

    fn next_monitor(&mut self) -> Option<KernelMonitor> {
        self.monitor.pop_front()
    }

    fn exit(&mut self) {
        self.exited = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_and_incoming() {
        let mut k = FakeKernel::default();
        let (mut f, fp) = k.build_frame("DL1XYZ", "DB0ABC 3 DB0XYZ", 3);
        assert_eq!(fp.path(), "DB0ABC 3 DB0XYZ");
        assert_eq!(k.qso_of(&mut f), 0);
        let q = k.connect(&mut f);
        assert_eq!(k.qso_of(&mut f), q);
        assert!(k.ialloc(q, 3));
        k.send_frame(q, b"abc");
        assert_eq!(k.stat(stat::STATE, q), 5 | STATE_RX_TEXT);
        assert_eq!(k.get_i(q), Some(b"abc".to_vec()));
        k.cmd(cmd::STOP_QSO, q);
        assert_eq!(k.stat(stat::STATE, q), 1);

        k.set_monitor(true);
        assert!(k.send_ui("DL1XYZ-1", "SABM", b"DB0IN"));
        let s = k.get_sabm("DL1XYZ-1");
        assert_ne!(s, 0);
        assert_eq!(k.frame_path(s).unwrap().dest, "DB0IN");
        k.cmd(cmd::SABM_RESP, s);
        assert_eq!(k.get_sabm("DL1XYZ-1"), 0);
        assert_eq!(k.stat(stat::STATE, s), 5);
        assert_eq!(k.next_monitor().unwrap().dest, "SABM");
        assert!(k.next_monitor().is_none());
    }
}
