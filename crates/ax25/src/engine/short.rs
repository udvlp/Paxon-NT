//! FlexNet's header compression on the links a node carries on over a neighbour: SABM and UA
//! tell the number of the link at each end, the other frames then have a short header with the
//! number of the receiving end instead of the addresses.

use super::*;

/// Numbers given to links: 1 to this.
const NUMBERS: u16 = 1000;
/// The largest number the short header holds.
const NUMBER_MAX: u16 = 0x3FFF;
/// Bytes of the short header: number and command bit, the call of the next station.
const HEADER: usize = 7;
/// After this many polls without an answer the headers are full: the other station may have
/// started again and know the number no more.
const FULL_TRIES: u32 = 3;
/// Once it has answered, short headers are tried again this many times until one comes from it
/// (they may get lost on the way as such).
const SHORT_RETRIES: u8 = 3;

/// The numbers of a link (0: none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Short {
    /// Ours: the other station's short headers carry it.
    pub(super) own: u16,
    /// The other station's, from its SABM or UA.
    pub(super) peer: u16,
    /// Full headers although the number is known.
    pub(super) full: bool,
    /// Short headers tried again since the last one that came.
    retries: u8,
    /// Full headers until the other station has answered one: they tell whether we are a DAMA
    /// master. `told`: a poll has gone out with one.
    pub(super) tell: bool,
    pub(super) told: bool,
    /// SABM without the number: the other station may not take it with one.
    pub(super) plain: bool,
}

/// The station that takes a frame next: the digipeater whose turn it is, or the destination.
fn next_station(dest: Callsign, via: &[Digi]) -> Callsign {
    via.iter().find(|d| !d.repeated).map_or(dest, |d| d.call)
}

/// A call in 40 bits: six characters of 6 bits (from the blank on), then the SSID.
fn call_bits(c: &Callsign) -> [u8; 5] {
    let call = c.call().as_bytes();
    let mut v = 0u64;
    for n in 0..6 {
        let b = call.get(n).copied().unwrap_or(b' ');
        v = (v << 6) | u64::from(b.wrapping_sub(b' ') & 0x3F);
    }
    v = (v << 4) | u64::from(c.ssid() & 0x0F);
    let [_, _, _, bits @ ..] = v.to_be_bytes();
    bits
}

/// A frame of ours as it goes out: with a short header if `number` is that of the other
/// station's end of the link.
pub(super) fn bytes(f: &Frame, number: Option<u16>) -> Vec<u8> {
    let full = f.encode();
    let Some(number) = number else { return full };
    let word = (number << 2) | (u16::from(f.cmd) << 1) | 1;
    let mut s = Vec::with_capacity(HEADER + 2 + f.info.len());
    s.extend(word.to_be_bytes());
    s.extend(call_bits(&next_station(f.dest, &f.via)));
    s.extend_from_slice(&full[14 + 7 * f.via.len()..]);
    s
}

/// The number in the information field of a SABM or UA (0: none that a short header holds).
/// None: another frame, or the field is no number.
pub(super) fn number(f: &Frame) -> Option<u16> {
    match (f.kind(), &f.info[..]) {
        (FrameKind::SABM | FrameKind::UA, &[h, l]) => {
            let n = u16::from_be_bytes([h, l]);
            Some(if n <= NUMBER_MAX { n } else { 0 })
        }
        _ => None,
    }
}

impl Core {
    /// Whether the link uses header compression if the other station does: one the node carries
    /// on for others, with a neighbour in the list as the next station. Not the link between
    /// the nodes themselves, nor a visitor at the node.
    pub(super) fn compresses(&self, l: &Link) -> bool {
        let Some(list) = &self.compression else { return false };
        let next = next_station(l.peer, &l.via);
        l.node && l.through().is_some() && !self.node.contains(&l.my) && list.contains(&next)
    }

    /// The number for the short header of a frame of the link; None: full header. The frames
    /// that set up a link or end it (SABM, UA, DM) always have the full one.
    pub(super) fn short_number(&self, l: &Link, f: &Frame) -> Option<u16> {
        let s = &l.short;
        let known = s.own != 0 && s.peer != 0 && !s.full && !s.tell;
        let kind = matches!(
            f.kind(),
            FrameKind::I
                | FrameKind::RR
                | FrameKind::RNR
                | FrameKind::REJ
                | FrameKind::DISC
                | FrameKind::FRMR
        );
        (known && kind && f.v2 && !l.ext).then_some(s.peer)
    }

    /// The information field of a SABM of ours: the number of the link.
    pub(super) fn sabm_info(&self, l: &Link) -> Vec<u8> {
        if l.short.own != 0 && !l.short.plain && !l.ext && self.compresses(l) {
            l.short.own.to_be_bytes().to_vec()
        } else {
            Vec::new()
        }
    }

    /// The information field of the UA to a SABM: the number of the link, if the SABM came
    /// with one.
    pub(super) fn ua_info(&self, l: &Link) -> Vec<u8> {
        if l.short.own != 0 && l.short.peer != 0 {
            l.short.own.to_be_bytes().to_vec()
        } else {
            Vec::new()
        }
    }

    /// A SABM has come: its number, or none, is the other station's from now on.
    pub(super) fn sabm_number(&self, l: &mut Link) {
        l.short.peer = if self.compresses(l) { self.rx_number } else { 0 };
        l.short.full = false;
        l.short.retries = 0;
        l.short.plain = false;
        if l.short.peer != 0 && l.short.own == 0 {
            l.short.own = self.free_number;
        }
    }

    /// The UA to our SABM has come.
    pub(super) fn ua_number(&self, l: &mut Link) {
        l.short.peer = if l.short.own != 0 { self.rx_number } else { 0 };
        l.short.full = !self.compresses(l);
        l.short.retries = 0;
    }

    /// A final has come: the other station has heard what the poll before told.
    pub(super) fn heard_told(&self, l: &mut Link) {
        if std::mem::take(&mut l.short.told) {
            l.short.tell = false;
        }
    }

    /// An answer to a poll with full header has come: the other station still has the link.
    pub(super) fn short_again(&self, l: &mut Link) {
        if l.short.full && l.short.retries < SHORT_RETRIES && self.compresses(l) {
            l.short.full = false;
            l.short.retries += 1;
        }
    }

    /// Polls remain without an answer: full headers after a few.
    pub(super) fn short_unanswered(&self, l: &mut Link) {
        l.short.full |= l.tries >= FULL_TRIES;
    }
}

impl Engine {
    /// The neighbours header compression is agreed with; none (as at the start): no
    /// compression. Links the node carries on for others ([`Engine::connect_as`],
    /// [`EventKind::NodeIncoming`] through the node) whose next station is one of them tell it
    /// their number and send short headers once it has told its own. A neighbour no longer in
    /// the list gets full headers, also on the links that are up.
    pub fn set_compression(&mut self, neighbours: &[Callsign]) {
        let c = &mut self.core;
        c.compression = Some(neighbours.to_vec());
        for l in &mut self.links {
            l.short.full |= !c.compresses(l);
        }
    }

    /// As before the first [`Engine::set_compression`]: there is no node any more.
    pub fn clear_compression(&mut self) {
        self.set_compression(&[]);
        self.core.compression = None;
    }

    /// The neighbours of [`Engine::set_compression`]; None: it has not been called.
    pub fn compression(&self) -> Option<&[Callsign]> {
        self.core.compression.as_deref()
    }

    /// A number no link has (0: there is none). It follows from the calls: after a restart a
    /// link the neighbour still knows does not find its number given to the next one.
    pub(super) fn free_number(
        &self,
        my: &Callsign,
        peer: &Callsign,
        node: Option<Callsign>,
    ) -> u16 {
        let calls: Vec<u8> =
            [Some(*my), Some(*peer), node].iter().flatten().flat_map(call_bits).collect();
        let start = (fingerprint(&calls, 0) >> 32) % u64::from(NUMBERS);
        (0..NUMBERS)
            .map(|n| (start as u16 + n) % NUMBERS + 1)
            .find(|n| self.links.iter().all(|l| l.short.own != *n))
            .unwrap_or(0)
    }

    /// Whether a received frame has a short header: bit 0 of the second byte, which is 0 in a
    /// call. Only a node that compresses knows them.
    pub(super) fn is_short(&self, raw: &[u8]) -> bool {
        self.core.compression.is_some() && raw.get(1).is_some_and(|b| b & 0x01 != 0)
    }

    /// A received frame with short header written out with the addresses of its link. None: it
    /// belongs to none of ours (another station's, or a number from before a restart).
    pub(super) fn write_out(&mut self, raw: &[u8]) -> Option<Vec<u8>> {
        if raw.len() <= HEADER {
            return None;
        }
        let word = u16::from_be_bytes([raw[0], raw[1]]);
        let (number, cmd) = (word >> 2, word & 0x02 != 0);
        let l = self.links.iter_mut().find(|l| {
            number != 0
                && l.short.own == number
                && l.through().is_some_and(|c| call_bits(&c)[..] == raw[2..HEADER])
        })?;
        // a SABM has the full header, and a modulo 128 link always
        if l.ext || matches!(FrameKind::from_ctl(raw[HEADER]), FrameKind::SABM | FrameKind::SABME) {
            return None;
        }
        if self.core.compresses(l) {
            l.short.full = false;
            l.short.retries = 0;
        }
        let head = Frame {
            dest: l.my,
            src: l.peer,
            via: reverse_path(&l.via),
            v2: true,
            cmd,
            // the short header does not say it: as in the last full one
            dama: l.dama,
            ..Frame::default()
        };
        let mut full = head.encode();
        full.truncate(14 + 7 * head.via.len());
        full.extend_from_slice(&raw[HEADER..]);
        Some(full)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_in_five_bytes() {
        // D B 0 A A A less 0x20: 24 22 10 21 21 21, in bits
        // 100100 100010 010000 100001 100001 100001, SSID 0011
        let c = Callsign::parse("DB0AAA-3").unwrap();
        assert_eq!(call_bits(&c), [0x92, 0x24, 0x21, 0x86, 0x13]);
        // K 4 X and three blanks: 101011 010100 111000 000000 000000 000000, SSID 0
        let c = Callsign::parse("K4X").unwrap();
        assert_eq!(call_bits(&c), [0xAD, 0x4E, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn numbers_are_told_apart() {
        // more links than numbers: each has its own, the rest none
        let mut e = Engine::new();
        let my = Callsign::parse("DG1FAZ").unwrap();
        for _ in 0..=NUMBERS {
            let mut l = Link::new(my, my, Vec::new());
            l.short.own = e.free_number(&my, &my, None);
            e.links.push(l);
        }
        let mut n: Vec<u16> = e.links.iter().map(|l| l.short.own).collect();
        assert_eq!(n.pop(), Some(0));
        n.sort_unstable();
        assert!(n.iter().copied().eq(1..=NUMBERS));
    }
}
