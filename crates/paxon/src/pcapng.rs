//! A recording of frames as Wireshark reads it: pcapng, an interface for each radio channel
//! (link type AX.25, 3), the times in milliseconds. Written block by block: a file that ends
//! at any time is complete.

use std::collections::HashMap;
use std::hash::Hash;

const SECTION: u32 = 0x0A0D_0D0A;
const INTERFACE: u32 = 1;
const PACKET: u32 = 6;
const LINKTYPE_AX25: u16 = 3;

/// The options of the blocks.
const APPLICATION: u16 = 4;
const INTERFACE_NAME: u16 = 2;
const RESOLUTION: u16 = 9;
const PACKET_FLAGS: u16 = 2;

/// The start of the file; `program` wrote it.
pub fn section(program: &str) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(0x1A2B_3C4Du32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    // the length of the section: not known
    b.extend((-1i64).to_le_bytes());
    option(&mut b, APPLICATION, program.as_bytes());
    block(SECTION, b)
}

/// The interfaces of a file, numbered as they come.
pub struct Interfaces<K>(HashMap<K, u32>);

impl<K> Default for Interfaces<K> {
    fn default() -> Self {
        Interfaces(HashMap::new())
    }
}

impl<K: Eq + Hash> Interfaces<K> {
    /// The blocks of a frame of the interface `key`, `at` milliseconds after 1970 (UTC); in
    /// front of its first frame the interface itself with its `name`.
    pub fn frame(
        &mut self,
        key: K,
        name: impl FnOnce() -> String,
        sent: bool,
        at: i64,
        data: &[u8],
    ) -> Vec<u8> {
        let next = self.0.len() as u32;
        let mut out = Vec::new();
        let number = *self.0.entry(key).or_insert_with(|| {
            out = interface(&name());
            next
        });
        out.extend(packet(number, sent, at.max(0) as u64, data));
        out
    }
}

fn interface(name: &str) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(LINKTYPE_AX25.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    // no limit of the length
    b.extend(0u32.to_le_bytes());
    option(&mut b, INTERFACE_NAME, name.as_bytes());
    // 10^-3 s
    option(&mut b, RESOLUTION, &[3]);
    block(INTERFACE, b)
}

fn packet(interface: u32, sent: bool, at: u64, data: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    let len = data.len() as u32;
    for v in [interface, (at >> 32) as u32, at as u32, len, len] {
        b.extend(v.to_le_bytes());
    }
    b.extend(data);
    pad(&mut b);
    // 1: received, 2: sent
    let direction = if sent { 2u32 } else { 1 };
    option(&mut b, PACKET_FLAGS, &direction.to_le_bytes());
    block(PACKET, b)
}

fn pad(b: &mut Vec<u8>) {
    b.resize(b.len().next_multiple_of(4), 0);
}

fn option(b: &mut Vec<u8>, code: u16, value: &[u8]) {
    let value = &value[..value.len().min(usize::from(u16::MAX))];
    b.extend(code.to_le_bytes());
    b.extend((value.len() as u16).to_le_bytes());
    b.extend(value);
    pad(b);
}

/// A block around `body`, whose options end here.
fn block(kind: u32, mut body: Vec<u8>) -> Vec<u8> {
    body.extend([0; 4]);
    let len = (body.len() + 12) as u32;
    let mut b = Vec::with_capacity(len as usize);
    b.extend(kind.to_le_bytes());
    b.extend(len.to_le_bytes());
    b.extend(body);
    b.extend(len.to_le_bytes());
    b
}

/// The blocks of a file with their kind and body; None: the lengths do not fit.
#[cfg(test)]
pub(crate) fn blocks(mut file: &[u8]) -> Option<Vec<(u32, Vec<u8>)>> {
    let word = |s: &[u8], i: usize| Some(u32::from_le_bytes(s.get(i..i + 4)?.try_into().ok()?));
    let mut out = Vec::new();
    while !file.is_empty() {
        let (kind, len) = (word(file, 0)?, word(file, 4)? as usize);
        if len % 4 != 0 || word(file, len.checked_sub(4)?)? as usize != len {
            return None;
        }
        out.push((kind, file[8..len - 4].to_vec()));
        file = &file[len..];
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file() {
        let mut file = section("Paxon");
        let mut i = Interfaces::default();
        let at = 0x0000_0001_0000_0002;
        file.extend(i.frame(7, || "AXUDP ä".into(), true, at, b"abcde"));
        file.extend(i.frame(7, || unreachable!(), false, at + 1, b"x"));
        file.extend(i.frame(8, || "KISS".into(), false, at + 2, b""));
        let b = blocks(&file).unwrap();
        let kinds: Vec<u32> = b.iter().map(|b| b.0).collect();
        assert_eq!(kinds, [SECTION, INTERFACE, PACKET, PACKET, INTERFACE, PACKET]);
        assert_eq!(b[0].1[..4], [0x4D, 0x3C, 0x2B, 0x1A]);
        assert_eq!(b[1].1[..2], [3, 0]);
        let mut first = Vec::new();
        for v in [0u32, 1, 2, 5, 5] {
            first.extend(v.to_le_bytes());
        }
        first.extend(b"abcde\0\0\0");
        first.extend([2, 0, 4, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(b[2].1, first);
        // received, on the second interface
        assert_eq!(b[3].1[28..32], [1, 0, 0, 0]);
        assert_eq!(b[5].1[..4], [1, 0, 0, 0]);
    }
}
