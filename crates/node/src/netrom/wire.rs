//! The bytes of NET/ROM and INP3 (PID 0xCF): packets of layer 3 and 4, NODES broadcasts, the
//! routing information (RIF) and the round trip text (L3RTT) of INP3, recorded ways (NRR).

use std::fmt;

use ax25::{Callsign, MAX_INFO};

/// The first byte of a NODES broadcast and of a RIF; no packet begins with it.
pub(super) const ROUTES: u8 = 0xFF;
/// The time (10 ms) that says "cannot be reached"; the longest horizon.
pub(super) const UNREACHABLE: u16 = 60_000;
/// Hops that are too many.
pub(super) const MAX_HOPS: u8 = 30;
/// The nodes in one broadcast at most.
pub(super) const BROADCAST_ENTRIES: usize = 11;
/// The options of a node kept and passed on at most.
pub(super) const MAX_OPTIONS: usize = 64;
/// The head of a packet.
pub(super) const HEAD: usize = 20;
/// The data of a packet at most.
pub(super) const MAX_DATA: usize = MAX_INFO - HEAD;

// What a packet is: the low bits of its last head byte.
pub(super) const EXTENSION: u8 = 0;
pub(super) const CONNECT: u8 = 1;
pub(super) const CONNECT_ACK: u8 = 2;
pub(super) const DISCONNECT: u8 = 3;
pub(super) const DISCONNECT_ACK: u8 = 4;
pub(super) const INFO: u8 = 5;
pub(super) const INFO_ACK: u8 = 6;
const KIND: u8 = 0x0F;
// The high bits.
/// The sender takes no more for now; with [`CONNECT_ACK`]: refused.
pub(super) const CHOKE: u8 = 0x80;
/// The packet expected next is missing.
pub(super) const NAK: u8 = 0x40;
/// The message goes on in the next packet.
pub(super) const MORE: u8 = 0x20;

const CALL: usize = 7;
const ALIAS: usize = 6;

/// Appends a call as an address field has it.
pub(super) fn put_call(out: &mut Vec<u8>, c: Callsign) {
    let call = c.call().as_bytes();
    out.extend((0..6).map(|n| call.get(n).copied().unwrap_or(b' ') << 1));
    out.push(0x60 | (c.ssid() << 1));
}

/// Reads an address field; None: no valid call.
pub(super) fn get_call(s: &[u8]) -> Option<Callsign> {
    let s = s.get(..CALL)?;
    let text: String = s[..6].iter().map(|&b| char::from(b >> 1)).collect();
    let call = text.trim_end_matches([' ', '\0']);
    if call.bytes().any(|b| !b.is_ascii_uppercase() && !b.is_ascii_digit()) {
        return None;
    }
    Callsign::parse(&format!("{call}-{}", (s[6] >> 1) & 0x0F))
}

/// The second name of a node, filled up with blanks.
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Alias([u8; ALIAS]);

impl Default for Alias {
    fn default() -> Alias {
        Alias([b' '; ALIAS])
    }
}

impl Alias {
    /// What is longer is cut.
    pub fn new(s: &[u8]) -> Alias {
        let mut a = Alias::default();
        for (to, &from) in a.0.iter_mut().zip(s) {
            *to = from;
        }
        a
    }

    /// Without the blanks (or zeros) at its end.
    pub fn bytes(&self) -> &[u8] {
        &self.0[..self.0.iter().rposition(|&b| b > b' ').map_or(0, |i| i + 1)]
    }

    pub fn is_empty(&self) -> bool {
        self.bytes().is_empty()
    }

    /// Not to be told to others.
    pub fn is_hidden(&self) -> bool {
        self.0[0] == b'#'
    }
}

/// Characters no terminal should get are shown as `?`.
impl fmt::Display for Alias {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let safe = |&b: &u8| if b.is_ascii_graphic() { char::from(b) } else { '?' };
        f.write_str(&self.bytes().iter().map(safe).collect::<String>())
    }
}

impl fmt::Debug for Alias {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

/// A packet of layer 3, with the fields of layer 4 in its head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Packet<'a> {
    pub src: Callsign,
    pub dest: Callsign,
    pub ttl: u8,
    /// The circuit, as the receiver numbers it (a connect: as the sender does).
    pub index: u8,
    pub id: u8,
    /// A [`CONNECT_ACK`] has the circuit of the sender in these two.
    pub tx: u8,
    pub rx: u8,
    pub op: u8,
    pub data: &'a [u8],
}

impl<'a> Packet<'a> {
    pub fn parse(s: &'a [u8]) -> Option<Packet<'a>> {
        if s.len() > MAX_INFO {
            return None;
        }
        let (h, data) = s.split_at_checked(HEAD)?;
        let (src, dest) = (get_call(h)?, get_call(&h[CALL..])?);
        let (ttl, index, id) = (h[14], h[15], h[16]);
        Some(Packet { src, dest, ttl, index, id, tx: h[17], rx: h[18], op: h[19], data })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut s = Vec::with_capacity(HEAD + self.data.len());
        put_call(&mut s, self.src);
        put_call(&mut s, self.dest);
        s.extend([self.ttl, self.index, self.id, self.tx, self.rx, self.op]);
        s.extend_from_slice(self.data);
        s
    }

    pub fn kind(&self) -> u8 {
        self.op & KIND
    }

    /// A recorded way ([`Hop`]).
    pub fn is_record(&self) -> bool {
        self.kind() == EXTENSION && self.index == 0 && self.id == 1
    }
}

/// The packet `s` with another TTL.
pub(super) fn with_ttl(s: &[u8], ttl: u8) -> Vec<u8> {
    let mut s = s.to_vec();
    if let Some(b) = s.get_mut(14) {
        *b = ttl;
    }
    s
}

/// What a connect carries. Extensions behind it are not used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Connect {
    pub window: u8,
    pub user: Callsign,
}

impl Connect {
    pub fn parse(s: &[u8]) -> Option<Connect> {
        Some(Connect { window: *s.first()?, user: get_call(&s[1..])? })
    }

    pub fn encode(&self, node: Callsign) -> Vec<u8> {
        let mut s = vec![self.window];
        put_call(&mut s, self.user);
        put_call(&mut s, node);
        s
    }
}

/// A node of a broadcast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub call: Callsign,
    pub alias: Alias,
    /// The best neighbour of the sender for it.
    pub via: Callsign,
    pub quality: u8,
}

/// The alias of the sender and the nodes it reaches; entries without a valid call are left
/// out.
pub(super) fn parse_broadcast(s: &[u8]) -> Option<(Alias, Vec<Entry>)> {
    let (&ROUTES, s) = s.split_first()? else { return None };
    let (alias, s) = s.split_at_checked(ALIAS)?;
    let entry = |e: &[u8; 21]| {
        Some(Entry {
            call: get_call(e)?,
            alias: Alias::new(&e[7..13]),
            via: get_call(&e[13..])?,
            quality: e[20],
        })
    };
    let entries = s.as_chunks().0.iter().take(BROADCAST_ENTRIES).filter_map(entry).collect();
    Some((Alias::new(alias), entries))
}

pub(super) fn broadcast(alias: Alias, entries: &[Entry]) -> Vec<u8> {
    let mut s = vec![ROUTES];
    s.extend(alias.0);
    for e in entries {
        put_call(&mut s, e.call);
        s.extend(e.alias.0);
        put_call(&mut s, e.via);
        s.push(e.quality);
    }
    s
}

/// A node of a RIF.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Rip {
    pub call: Callsign,
    pub hops: u8,
    /// In 10 ms.
    pub time: u16,
    /// As received: each its length (with itself and the type), type, data.
    pub options: Vec<u8>,
}

/// The nodes of a RIF up to the first byte that does not fit.
pub(super) fn parse_rif(s: &[u8]) -> Vec<Rip> {
    let mut all = Vec::new();
    let Some((&ROUTES, mut s)) = s.split_first() else { return all };
    while let Some((h, rest)) = s.split_at_checked(10) {
        s = rest;
        let mut options = Vec::new();
        // the end of the frame ends a node as well
        while let Some(&len) = s.first() {
            let len = usize::from(len);
            if len == 0 {
                s = &s[1..];
                break;
            }
            let Some((option, rest)) = s.split_at_checked(len).filter(|_| len > 1) else {
                return all;
            };
            if options.len() + len < MAX_OPTIONS {
                options.extend_from_slice(option);
            }
            s = rest;
        }
        if let Some(call) = get_call(h) {
            all.push(Rip { call, hops: h[7], time: u16::from_be_bytes([h[8], h[9]]), options });
        }
    }
    all
}

/// Appends a node to a RIF (that begins with [`ROUTES`]).
pub(super) fn put_rip(out: &mut Vec<u8>, r: &Rip) {
    put_call(out, r.call);
    out.push(r.hops);
    out.extend(r.time.to_be_bytes());
    out.extend_from_slice(&r.options);
    out.push(0);
}

/// The option with the alias; none without one.
pub(super) fn alias_option(a: Alias) -> Vec<u8> {
    match a.bytes() {
        [] => Vec::new(),
        b => [&[b.len() as u8 + 2, 0], b].concat(),
    }
}

/// The alias among the options.
pub(super) fn alias_of(mut options: &[u8]) -> Option<Alias> {
    while let [len, kind, ..] = options {
        let (option, rest) = options.split_at_checked(usize::from(*len).max(2))?;
        if *kind == 0 {
            return Some(Alias::new(&option[2..])).filter(|a| !a.is_empty());
        }
        options = rest;
    }
    None
}

/// The text of an L3RTT packet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RoundTrip {
    /// The time stamp (ms), the smoothed and the last round trip of its sender (10 ms); the
    /// last has no meaning to others.
    pub numbers: [u64; 4],
    pub alias: String,
    pub program: String,
    /// The longest time the sender wants to hear of.
    pub horizon: Option<u32>,
    pub inp3: bool,
}

const ROUND_TRIP: &str = "L3RTT:";
const LEVEL: &str = "LEVEL3_V2.1";

impl RoundTrip {
    pub fn parse(s: &[u8]) -> Option<RoundTrip> {
        let text = String::from_utf8_lossy(s);
        let line = text.split('\r').next()?.strip_prefix(ROUND_TRIP)?;
        let mut words = line.split_ascii_whitespace().peekable();
        let mut numbers = [0; 4];
        for (i, n) in numbers.iter_mut().enumerate() {
            match words.peek().and_then(|w| w.parse().ok()) {
                Some(v) => *n = v,
                None if i == 0 => return None,
                None => break,
            }
            words.next();
        }
        let named = |w: &&str| !w.starts_with('$') && *w != LEVEL;
        let alias = words.next_if(named).unwrap_or_default().to_string();
        let mut r = RoundTrip { numbers, alias, program: "".into(), horizon: None, inp3: false };
        while let Some(w) = words.next() {
            if w == LEVEL {
                r.program = words.next_if(named).unwrap_or_default().to_string();
            } else if w == "$N" {
                r.inp3 = true;
            } else if let Some(n) = w.strip_prefix("$M").and_then(|n| n.parse().ok()) {
                r.horizon = Some(n);
            }
        }
        Some(r)
    }

    pub fn encode(&self) -> Vec<u8> {
        let [a, b, c, d] = self.numbers;
        let mut s = format!("{ROUND_TRIP}{a:11}{b:11}{c:11}{d:11} {:<6} {LEVEL}", self.alias);
        if !self.program.is_empty() {
            s += &format!(" {}", self.program);
        }
        if let Some(h) = self.horizon {
            s += &format!(" $M{h}");
        }
        if self.inp3 {
            s += " $N";
        }
        s.push('\r');
        s.into_bytes()
    }
}

/// A node a recording packet has passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Hop {
    pub call: Callsign,
    /// The TTL the packet left it with.
    pub ttl: u8,
    /// Here it turned back.
    pub turned: bool,
}

pub(super) const HOP: usize = 8;
const TURNED: u8 = 0x80;

/// None: not a recorded way.
pub(super) fn parse_hops(s: &[u8]) -> Option<Vec<Hop>> {
    let hop = |h: &[u8; HOP]| {
        Some(Hop { call: get_call(h)?, ttl: h[7] & !TURNED, turned: h[7] & TURNED != 0 })
    };
    s.len().is_multiple_of(HOP).then(|| s.as_chunks().0.iter().map(hop).collect())?
}

pub(super) fn put_hop(out: &mut Vec<u8>, h: Hop) {
    put_call(out, h.call);
    out.push(h.ttl | if h.turned { TURNED } else { 0 });
}
