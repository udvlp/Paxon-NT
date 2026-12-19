//! A link across a restart of the program, as "Name=value" lines.

use super::*;

impl Engine {
    /// A link across a restart of the program: what the link shares with the other station as
    /// "Name=value" lines (calls, path, sequence numbers, I frames not yet acknowledged or not
    /// yet sent, received ones not yet passed to the host). Only a link in information
    /// transfer that is not being cleared.
    pub fn export_link(&self, handle: u32) -> Option<Vec<String>> {
        let l = &self.links[self.link_index(handle)?];
        if l.incoming() || l.state < State::InfoTransfer || l.flags.disc_after_data {
            return None;
        }
        // After REJ (one frame at a time) V(S) may stand at the frame to be repeated; the other
        // station may hold the frames up to the old V(S).
        let mut vs = if l.flags.one_by_one { l.old_vs } else { l.vs };
        if (vs.wrapping_sub(l.va) & l.m()) as usize > l.send_list.len() {
            vs = (l.va + l.send_list.len() as u8) & l.m();
        }
        let mut v = vec![
            format!("My={}", l.my),
            format!("Path={}", l.path()),
            format!("VS={vs}"),
            format!("VR={}", l.vr),
            format!("VA={}", l.va),
            format!("Srtt={}", l.srtt),
        ];
        if l.ext {
            v.push("Mod=128".to_string());
        }
        v.extend(l.send_list.iter().map(|d| format!("S={}", hex(d))));
        v.extend(l.rcvd_list.iter().map(|d| format!("R={}", hex(d))));
        Some(v)
    }

    /// Sets up an exported link again under `handle` and asks the other station for its state
    /// at once (RR command with poll, as after T1). False: invalid values or the link exists.
    pub fn import_link<S: AsRef<str>>(&mut self, handle: u32, values: &[S]) -> bool {
        if handle == 0 || self.link_index(handle).is_some() {
            return false;
        }
        let value = |name: &str| -> &str {
            values
                .iter()
                .find_map(|s| {
                    let s = s.as_ref();
                    let (n, v) = s.split_once('=')?;
                    n.eq_ignore_ascii_case(name).then_some(v)
                })
                .unwrap_or("")
        };
        let Some(my) = Callsign::parse(value("My")) else { return false };
        let Some((peer, via)) = parse_path(value("Path")) else { return false };
        if my == peer || self.find_link(&my, &peer).is_some() {
            return false;
        }
        let ext = value("Mod") == "128";
        let m: u8 = if ext { 0x7F } else { 0x07 };
        let seq = |name: &str| {
            crate::frame::parse_int(value(name))
                .filter(|v| (0..=m as i64).contains(v))
                .map(|v| v as u8)
        };
        let (Some(vs), Some(vr), Some(va)) = (seq("VS"), seq("VR"), seq("VA")) else {
            return false;
        };
        let srtt = crate::frame::parse_int(value("Srtt")).unwrap_or(0);
        let mut l = Link::new(my, peer, via);
        for s in values {
            let s = s.as_ref();
            let Some((n, v)) = s.split_once('=') else { continue };
            if n == "S" || n == "R" {
                // an I frame without data is valid (and lands in the received list as well)
                let Some(d) = unhex(v) else { return false };
                if n == "S" { l.send_list.push_back(d) } else { l.rcvd_list.push_back(d) }
            }
        }
        if (vs.wrapping_sub(va) & m) as usize > l.send_list.len() {
            return false;
        }
        let c = &mut self.core;
        l.ext = ext;
        c.init_link(&mut l);
        c.set_isrtt(&mut l);
        if (RTT_MIN as i64..=RTT_MAX as i64).contains(&srtt) {
            l.srtt = srtt as u32;
            l.it1 = A3 * l.srtt;
        }
        l.vs = vs;
        l.vr = vr;
        l.va = va;
        l.ltxd_nr = vr;
        l.handle = handle;
        if handle >= c.next_handle {
            c.next_handle = handle + 1;
        }
        // Frames may have been lost while the program was not running: ask, as after T1. The
        // answer acknowledges what has arrived; the rest is sent again.
        l.state = State::WaitAck;
        l.flags.dirty = true;
        l.flags.peer_up = true;
        c.send_s(&mut l, Supervisory::Rr, true);
        self.links.push(l);
        true
    }
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02X}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}
