//! A link across a restart of the program.

use super::*;

/// A link across a restart of the program: what the link shares with the other station
/// (calls, path, sequence numbers, I frames not yet acknowledged or not yet sent, received ones
/// not yet passed to the host). [`Engine::link_snapshot`] takes it, [`Engine::restore_link`]
/// sets the link up again.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LinkSnapshot {
    /// The own call of the link.
    pub my: String,
    /// The other station and the digipeaters towards it ("CALL DIGI DIGI").
    pub path: String,
    pub vs: u8,
    pub vr: u8,
    pub va: u8,
    /// The smoothed round trip time in ms.
    pub srtt: u32,
    /// AX.25 2.2 with modulo 128.
    #[serde(default)]
    pub modulo_128: bool,
    /// I frames not yet acknowledged or not yet sent (hexadecimal in the files).
    #[serde(default, with = "hex_list")]
    pub send: Vec<Vec<u8>>,
    /// I frames received, not yet passed to the host.
    #[serde(default, with = "hex_list")]
    pub received: Vec<Vec<u8>>,
}

impl LinkSnapshot {
    /// The link as the Delphi version and earlier versions of this program wrote it: lines
    /// "Name=value" (`My`, `Path`, `VS`, `VR`, `VA`, `Srtt`, `Mod=128`; `S` and `R` once per
    /// I frame, in hexadecimal). None if a value cannot be read; whether the numbers fit the
    /// link is for [`Engine::restore_link`] to check.
    pub fn from_values<S: AsRef<str>>(values: &[S]) -> Option<LinkSnapshot> {
        let value = |name: &str| -> &str {
            values
                .iter()
                .find_map(|s| {
                    let (n, v) = s.as_ref().split_once('=')?;
                    n.eq_ignore_ascii_case(name).then_some(v)
                })
                .unwrap_or("")
        };
        let seq =
            |name: &str| crate::frame::parse_int(value(name)).and_then(|v| u8::try_from(v).ok());
        let mut s = LinkSnapshot {
            my: value("My").to_string(),
            path: value("Path").to_string(),
            vs: seq("VS")?,
            vr: seq("VR")?,
            va: seq("VA")?,
            // a value that is no round trip time is passed over when the link is restored
            srtt: crate::frame::parse_int(value("Srtt"))
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(0),
            modulo_128: value("Mod") == "128",
            ..LinkSnapshot::default()
        };
        for v in values {
            let Some((n, v)) = v.as_ref().split_once('=') else { continue };
            // an I frame without data is valid (and lands in the received list as well)
            match n {
                "S" => s.send.push(unhex(v)?),
                "R" => s.received.push(unhex(v)?),
                _ => {}
            }
        }
        Some(s)
    }
}

impl Engine {
    /// The link to keep across a restart of the program; only a link in information transfer
    /// that is not being cleared, and none of the node.
    pub fn link_snapshot(&self, handle: u32) -> Option<LinkSnapshot> {
        let l = &self.links[self.link_index(handle)?];
        if l.node || l.incoming() || l.state < State::InfoTransfer || l.flags.disc_after_data {
            return None;
        }
        // After REJ (one frame at a time) V(S) may stand at the frame to be repeated; the other
        // station may hold the frames up to the old V(S).
        let mut vs = if l.flags.one_by_one { l.old_vs } else { l.vs };
        if (vs.wrapping_sub(l.va) & l.m()) as usize > l.send_list.len() {
            vs = (l.va + l.send_list.len() as u8) & l.m();
        }
        Some(LinkSnapshot {
            my: l.my.to_string(),
            path: l.path(),
            vs,
            vr: l.vr,
            va: l.va,
            srtt: l.srtt,
            modulo_128: l.ext,
            send: l.send_list.iter().map(|i| i.data.clone()).collect(),
            received: l.rcvd_list.iter().map(|i| i.data.clone()).collect(),
        })
    }

    /// Sets up a link kept across a restart again under `handle` and asks the other station
    /// for its state at once (RR command with poll, as after T1). False: invalid values or the
    /// link exists.
    pub fn restore_link(&mut self, handle: u32, s: &LinkSnapshot) -> bool {
        if handle == 0 || self.link_index(handle).is_some() {
            return false;
        }
        let Some(my) = Callsign::parse(&s.my) else { return false };
        let Some((peer, via)) = parse_path(&s.path) else { return false };
        if my == peer || self.find_link(&my, &peer, None).is_some() {
            return false;
        }
        let ext = s.modulo_128;
        let m: u8 = if ext { 0x7F } else { 0x07 };
        let (vs, vr, va) = (s.vs, s.vr, s.va);
        if vs > m || vr > m || va > m || (vs.wrapping_sub(va) & m) as usize > s.send.len() {
            return false;
        }
        let mut l = Link::new(my, peer, via);
        l.send_list.extend(s.send.iter().cloned().map(Info::text));
        l.rcvd_list.extend(s.received.iter().cloned().map(Info::text));
        let c = &mut self.core;
        l.ext = ext;
        c.init_link(&mut l);
        c.set_isrtt(&mut l);
        if (RTT_MIN..=RTT_MAX).contains(&s.srtt) {
            l.srtt = s.srtt;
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

/// I frames as a list of hexadecimal strings.
mod hex_list {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub(super) fn serialize<S: Serializer>(v: &[Vec<u8>], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(v.iter().map(|d| super::hex(d)))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec<u8>>, D::Error> {
        Vec::<String>::deserialize(d)?
            .iter()
            .map(|h| {
                super::unhex(h).ok_or_else(|| D::Error::custom(format!("not hexadecimal: {h}")))
            })
            .collect()
    }
}
