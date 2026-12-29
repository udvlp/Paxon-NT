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
    /// What the other station takes (XID): the window, the bytes of an I field. 0: not known
    /// (kept by a version before).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub window: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub info: u32,
    /// I frames not yet acknowledged or not yet sent (hexadecimal in the files).
    #[serde(default, with = "hex_list")]
    pub send: Vec<Vec<u8>>,
    /// I frames received, not yet passed to the host.
    #[serde(default, with = "hex_list")]
    pub received: Vec<Vec<u8>>,
    /// Segments received of a longer data unit: data, PID, segments still to come.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segments: Option<(Vec<u8>, u8, u8)>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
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

/// An I frame with its PID.
type Piece = (u8, Vec<u8>);

/// A link of the node across a restart, as [`LinkSnapshot`]: with the way as its frames carry
/// it, the PID of each I frame and the numbers of the header compression.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NodeLinkSnapshot {
    my: Callsign,
    peer: Callsign,
    via: Vec<Digi>,
    vs: u8,
    vr: u8,
    va: u8,
    srtt: u32,
    modulo_128: bool,
    /// What the other station takes (XID): the window, the bytes of an I field.
    window: u32,
    info: usize,
    send: Vec<Piece>,
    received: Vec<Piece>,
    /// Segments received of a longer data unit: data, PID, segments still to come.
    segments: Option<(Vec<u8>, u8, u8)>,
    /// The numbers of the header compression, ours and the other station's.
    own_number: u16,
    peer_number: u16,
    full_headers: bool,
}

impl Link {
    /// Whether the link can go on after a restart: in information transfer and not being
    /// cleared.
    fn can_be_kept(&self) -> bool {
        !self.incoming() && self.state >= State::InfoTransfer && !self.flags.disc_after_data
    }

    /// V(S) as the other station may know it.
    fn kept_vs(&self) -> u8 {
        // After REJ (one frame at a time) V(S) may stand at the frame to be repeated; the other
        // station may hold the frames up to the old V(S).
        let vs = if self.flags.one_by_one { self.old_vs } else { self.vs };
        if (vs.wrapping_sub(self.va) & self.m()) as usize > self.send_list.len() {
            return (self.va + self.send_list.len() as u8) & self.m();
        }
        vs
    }
}

/// What a kept link shares with the other station, but for the calls and the frames.
struct Numbers {
    vs: u8,
    vr: u8,
    va: u8,
    srtt: u32,
    /// 0: not known.
    window: u32,
    info: usize,
    segments: Option<(Vec<u8>, u8, u8)>,
}

impl Engine {
    /// The link to keep across a restart of the program; only a link in information transfer
    /// that is not being cleared, and none of the node.
    pub fn link_snapshot(&self, handle: u32) -> Option<LinkSnapshot> {
        let l = &self.links[self.link_index(handle)?];
        if l.node || !l.can_be_kept() {
            return None;
        }
        Some(LinkSnapshot {
            my: l.my.to_string(),
            path: l.path(),
            vs: l.kept_vs(),
            vr: l.vr,
            va: l.va,
            srtt: l.srtt,
            modulo_128: l.ext,
            window: l.peer_k,
            info: l.peer_n1 as u32,
            send: l.send_list.iter().map(|i| i.data.clone()).collect(),
            received: l.rcvd_list.iter().map(|i| i.data.clone()).collect(),
            segments: l.seg.clone(),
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
        let mut l = Link::new(my, peer, via);
        l.send_list.extend(s.send.iter().cloned().map(Info::text));
        l.rcvd_list.extend(s.received.iter().cloned().map(Info::text));
        l.ext = s.modulo_128;
        let numbers = Numbers {
            vs: s.vs,
            vr: s.vr,
            va: s.va,
            srtt: s.srtt,
            window: s.window,
            info: s.info as usize,
            segments: s.segments.clone(),
        };
        self.go_on(handle, l, numbers)
    }

    /// The link of the node to keep across a restart; None: it is none, or one that is only
    /// being set up or cleared.
    pub fn node_link_snapshot(&self, handle: u32) -> Option<NodeLinkSnapshot> {
        let l = &self.links[self.link_index(handle)?];
        if !l.node || !l.can_be_kept() {
            return None;
        }
        let pieces = |all: &VecDeque<Info>| all.iter().map(|i| (i.pid, i.data.clone())).collect();
        Some(NodeLinkSnapshot {
            my: l.my,
            peer: l.peer,
            via: l.via.clone(),
            vs: l.kept_vs(),
            vr: l.vr,
            va: l.va,
            srtt: l.srtt,
            modulo_128: l.ext,
            window: l.peer_k,
            info: l.peer_n1,
            send: pieces(&l.send_list),
            received: pieces(&l.rcvd_list),
            segments: l.seg.clone(),
            own_number: l.short.own,
            peer_number: l.short.peer,
            full_headers: l.short.full,
        })
    }

    /// As [`Engine::restore_link`], for a link of the node; after [`Engine::set_compression`].
    pub fn restore_node_link(&mut self, handle: u32, s: &NodeLinkSnapshot) -> bool {
        if handle == 0 || self.link_index(handle).is_some() {
            return false;
        }
        let mut l = Link::new(s.my, s.peer, s.via.clone());
        let pieces = |all: &[Piece]| -> VecDeque<Info> {
            all.iter().map(|(pid, data)| Info { pid: *pid, data: data.clone() }).collect()
        };
        l.node = true;
        l.send_list = pieces(&s.send);
        l.rcvd_list = pieces(&s.received);
        l.ext = s.modulo_128;
        l.short.own = s.own_number;
        l.short.peer = s.peer_number;
        l.short.full = s.full_headers || !self.core.compresses(&l);
        let numbers = Numbers {
            vs: s.vs,
            vr: s.vr,
            va: s.va,
            srtt: s.srtt,
            window: s.window,
            info: s.info,
            segments: s.segments.clone(),
        };
        self.go_on(handle, l, numbers)
    }

    /// Takes in a kept link and asks the other station for its state.
    fn go_on(&mut self, handle: u32, mut l: Link, n: Numbers) -> bool {
        let valid = l.my.is_valid() && l.peer.is_valid() && l.via.iter().all(|d| d.call.is_valid());
        if !valid
            || l.via.len() > MAX_DIGIS
            || l.my == l.peer
            || self.find_link(&l.my, &l.peer, l.through()).is_some()
        {
            return false;
        }
        let m = l.m();
        let Numbers { vs, vr, va, srtt, window, info, segments } = n;
        if vs > m || vr > m || va > m || (vs.wrapping_sub(va) & m) as usize > l.send_list.len() {
            return false;
        }
        if window > 0 {
            l.peer_k = window;
        }
        if info > 0 {
            l.peer_n1 = info;
        }
        let c = &mut self.core;
        c.init_link(&mut l);
        l.seg = segments;
        c.set_isrtt(&mut l);
        if (RTT_MIN..=RTT_MAX).contains(&srtt) {
            l.srtt = srtt;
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
        l.flags.restored = true;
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
