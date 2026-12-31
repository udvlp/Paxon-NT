//! The packets of Robust Packet: frames with their addresses compressed.
//!
//! The first byte has the speed recommended to the receiver in bits 5 and 6. A packet with one
//! frame has the number of bytes filled up in bits 0 to 4, then the addresses, the rest of the
//! frame and its FCS as AX.25 has it, over the addresses before the compression. A packet with
//! several (bit 7) has their number less one in bits 0 to 2, then each with its length (two
//! bytes, low one first), the first one with the addresses, of the others the part from the
//! control byte on, and an FCS over all. The highest bit of a length says that the frame is a
//! command.

use super::Speed;
use super::code::{MAX_LENGTH, fitting_length};
use super::links::Links;
use crate::hdlc;

/// The most frames in a packet.
const MAX_FRAMES: usize = 8;
/// An address in AX.25, and compressed: six characters to the base 40 and the byte of the SSID.
const ADDRESS: usize = 7;
const SHORT_ADDRESS: usize = 5;
/// The most addresses of a frame.
const MAX_ADDRESSES: usize = 10;
/// The bit of an SSID's byte that ends the addresses, and the one for commands and responses.
const LAST: u8 = 0x01;
const COMMAND: u8 = 0x80;
/// The bits of a length, and the one for a command.
const LENGTH: u16 = 0x1FF;
const LENGTH_COMMAND: u16 = 0x8000;
/// The most bytes that may be filled up in a packet with one frame.
const MAX_FILL: usize = 31;
/// The first byte of a packet with several frames.
const SEVERAL: u8 = 0x80;

/// A packet to be sent: its bytes before the coding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Packet {
    pub speed: Speed,
    pub data: Vec<u8>,
}

/// The most bytes of a packet with several frames.
fn most(speed: Speed) -> usize {
    match speed {
        Speed::R300 => 300,
        Speed::R600 => 560,
    }
}

/// How many addresses the frame has; None: no frame that can go in a packet.
fn addresses(frame: &[u8]) -> Option<usize> {
    let n = frame.as_chunks::<ADDRESS>().0.iter().position(|a| a[6] & LAST != 0)? + 1;
    ((2..=MAX_ADDRESSES).contains(&n) && frame.len() > n * ADDRESS).then_some(n)
}

/// The stations of a frame, to and from, without the bits of their SSIDs' bytes that change.
pub(super) fn stations(frame: &[u8]) -> Option<([u8; ADDRESS], [u8; ADDRESS])> {
    addresses(frame)?;
    let of = |i: usize| {
        let mut a: [u8; ADDRESS] = frame[i * ADDRESS..(i + 1) * ADDRESS].try_into().ok()?;
        a[6] &= 0x1E;
        Some(a)
    };
    Some((of(0)?, of(1)?))
}

fn control(frame: &[u8]) -> Option<u8> {
    frame.get(addresses(frame)? * ADDRESS).copied()
}

/// A frame of a kind without numbers (SABM, UA, UI, ...).
pub(super) fn is_unnumbered(frame: &[u8]) -> bool {
    control(frame).is_some_and(|c| c & 3 == 3)
}

fn is_ui(frame: &[u8]) -> bool {
    control(frame).is_some_and(|c| c & 0xEF == 0x03)
}

/// The addresses compressed; None: one has a character that no callsign has.
fn compress(addresses: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for a in addresses.as_chunks::<ADDRESS>().0 {
        let mut n = 0u32;
        for &c in a[..6].iter().rev() {
            let digit = match c >> 1 {
                _ if c & 1 != 0 => return None,
                c @ b'A'..=b'Z' => c - b'A',
                c @ b'0'..=b'9' => c - b'0' + 26,
                b' ' => 36,
                _ => return None,
            };
            n = n * 40 + u32::from(digit);
        }
        out.extend(n.to_le_bytes());
        out.push(a[6]);
    }
    Some(out)
}

/// The addresses at the start of `data` as AX.25 has them, and how many there are.
fn expand(data: &[u8]) -> Option<(Vec<u8>, usize)> {
    let mut out = Vec::new();
    for (i, &[a, b, c, d, ssid]) in
        data.as_chunks::<SHORT_ADDRESS>().0.iter().take(MAX_ADDRESSES).enumerate()
    {
        let mut n = u32::from_le_bytes([a, b, c, d]);
        for _ in 0..6 {
            let c = match (n % 40) as u8 {
                digit @ 0..26 => digit + b'A',
                digit @ 26..36 => digit - 26 + b'0',
                36 => b' ',
                _ => return None,
            };
            out.push(c << 1);
            n /= 40;
        }
        out.push(ssid);
        if ssid & LAST != 0 {
            return (n == 0 && i > 0).then_some((out, i + 1));
        }
    }
    None
}

/// Whether `next` can follow `first` in a packet: the same addresses, none of them a frame
/// without numbers, and `next` marked as a command or a response.
fn same_link(first: &[u8], next: &[u8]) -> bool {
    let (Some(n), Some(m)) = (addresses(first), addresses(next)) else { return false };
    let marked = (next[6] ^ next[13]) & COMMAND != 0;
    let same = (0..n * ADDRESS).all(|i| {
        let differ = first[i] ^ next[i];
        differ == 0 || (matches!(i, 6 | 13) && differ == COMMAND)
    });
    n == m && marked && same && !is_unnumbered(first) && !is_unnumbered(next)
}

/// Puts the frames into packets, in their order; UI frames go with the speed `ui`. A frame that
/// fits into none is left out.
pub(super) fn pack(frames: &[Vec<u8>], links: &Links, ui: Speed) -> Vec<Packet> {
    let mut packets = Vec::new();
    let mut rest = frames;
    while let Some(first) = rest.first() {
        let (speed, advised) = match links.speeds(first) {
            (_, advised) if is_ui(first) => (ui, advised),
            speeds => speeds,
        };
        let addresses = addresses(first).unwrap_or_default();
        let body = |f: &[u8]| 2 + f.len().saturating_sub(addresses * ADDRESS);
        // with the first byte, the addresses, the FCS and the 0 at the end
        let mut length = 4 + addresses * SHORT_ADDRESS + body(first);
        let mut fits = |f: &[u8]| {
            length += body(f);
            length <= most(speed) && same_link(first, f)
        };
        let more = rest[1..].iter().take(MAX_FRAMES - 1).take_while(|f| fits(f)).count();
        let (now, later) = rest.split_at(1 + more);
        rest = later;
        packets.extend(together(now, advised).map(|data| Packet { speed, data }));
    }
    packets
}

/// The packet with these frames of one link.
fn together(frames: &[Vec<u8>], advised: Speed) -> Option<Vec<u8>> {
    let first = frames.first()?;
    let n = addresses(first)?;
    let (head, body) = first.split_at(n * ADDRESS);
    let short = compress(head)?;
    let advised = u8::from(advised == Speed::R600) << 5;
    let filled = |mut data: Vec<u8>| {
        // the last byte is always 0
        let length = fitting_length(data.len() + 1).filter(|&l| l <= MAX_LENGTH)?;
        let fill = length - data.len() - 1;
        data.resize(length, 0);
        Some((data, fill))
    };
    if frames.len() == 1 {
        let mut data = vec![advised];
        data.extend(&short);
        data.extend(body);
        data.extend(hdlc::fcs(first).to_le_bytes());
        let (mut data, fill) = filled(data)?;
        if fill <= MAX_FILL {
            data[0] |= fill as u8;
            return Some(data);
        }
        // one length leaves more to fill up than the byte can say: as several frames
    }
    let mut data = vec![SEVERAL | advised | (frames.len() - 1) as u8];
    let length = |n: usize| u16::try_from(n).ok().filter(|&n| n <= LENGTH);
    data.extend(length(short.len() + body.len())?.to_le_bytes());
    data.extend(short);
    data.extend(body);
    for f in &frames[1..] {
        let body = &f[n * ADDRESS..];
        let command = if f[6] & COMMAND != 0 { LENGTH_COMMAND } else { 0 };
        data.extend((length(body.len())? | command).to_le_bytes());
        data.extend(body);
    }
    data.extend(hdlc::fcs(&data).to_le_bytes());
    Some(filled(data)?.0)
}

/// The frames of a packet received, and the speed its sender wants to hear; None: damaged.
pub(super) fn unpack(data: &[u8]) -> Option<(Vec<Vec<u8>>, Speed)> {
    let (&first, rest) = data.split_first()?;
    let wanted = if first >> 5 & 3 == 1 { Speed::R600 } else { Speed::R300 };
    if first & SEVERAL == 0 {
        let fill = usize::from(first) & MAX_FILL;
        let rest = rest.get(..rest.len().checked_sub(1 + fill)?)?;
        let (mut frame, n) = expand(rest)?;
        frame.extend(&rest[n * SHORT_ADDRESS..]);
        if frame.len() < n * ADDRESS + 3 || !hdlc::check(&frame) {
            return None;
        }
        frame.truncate(frame.len() - 2);
        return Some((vec![frame], wanted));
    }
    let mut at = 1;
    let mut parts = Vec::new();
    for _ in 0..=first & 7 {
        let length = u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?);
        at += 2;
        let part = data.get(at..at + usize::from(length & LENGTH))?;
        at += part.len();
        parts.push((part, length & LENGTH_COMMAND != 0));
    }
    if !hdlc::check(data.get(..at + 2)?) {
        return None;
    }
    let (&(part, _), others) = parts.split_first()?;
    let (mut head, n) = expand(part)?;
    let mut frames = vec![[&head, part.get(n * SHORT_ADDRESS..)?].concat()];
    for &(body, command) in others {
        let (to, from) = if command { (COMMAND, 0) } else { (0, COMMAND) };
        head[6] = head[6] & !COMMAND | to;
        head[13] = head[13] & !COMMAND | from;
        frames.push([&head, body].concat());
    }
    // (a frame has a control byte at least)
    frames.retain(|f| f.len() > n * ADDRESS);
    Some((frames, wanted))
}

#[cfg(test)]
mod tests {
    use super::super::Speeds;
    use super::*;

    /// A frame of DG1FAZ to `to`, by way of a digipeater.
    fn frame(to: &str, command: bool, control: u8, text: &[u8]) -> Vec<u8> {
        let mut f = Vec::new();
        for (call, ssid) in [(to, 0x60), ("DG1FAZ", 0x74), ("DB0XYZ", 0xE1)] {
            f.extend(format!("{call:6}").bytes().map(|c| c << 1));
            f.push(ssid);
        }
        f[if command { 6 } else { 13 }] |= COMMAND;
        f.push(control);
        f.extend(text);
        f
    }

    fn i_frame(number: u8, n: usize) -> Vec<u8> {
        let text: Vec<u8> = [0xF0].into_iter().chain((0..n).map(|i| i as u8)).collect();
        frame("DL1ABC", number != 2, number << 1, &text)
    }

    fn back(packets: &[Packet]) -> Vec<Vec<u8>> {
        packets.iter().flat_map(|p| unpack(&p.data).expect("whole").0).collect()
    }

    #[test]
    fn a_frame_of_every_length() {
        for n in 0..=330 {
            let f = i_frame(1, n);
            let packets = pack(std::slice::from_ref(&f), &Links::default(), Speed::R600);
            assert_eq!(packets.len(), 1, "{n}");
            assert_eq!(packets[0].speed, Speed::R300);
            assert_eq!(packets[0].data.last(), Some(&0));
            assert_eq!(back(&packets), [f], "{n}");
        }
    }

    #[test]
    fn frames_of_a_link_share_packets() {
        let frames: Vec<Vec<u8>> = (0..7).map(|i| i_frame(i, 60)).collect();
        let packets = pack(&frames, &Links::default(), Speed::R300);
        // 300 bytes at most: 4 + 15 + 4 * 64
        assert_eq!(packets.len(), 2);
        assert_eq!(packets[0].data[0], SEVERAL | 3);
        assert_eq!(back(&packets), frames);
        // short ones: eight at most
        let frames: Vec<Vec<u8>> = (0..9).map(|_| frame("DL1ABC", false, 0x01, &[])).collect();
        let packets = pack(&frames, &Links::default(), Speed::R300);
        assert_eq!(packets.len(), 2);
        assert_eq!(back(&packets), frames);
    }

    #[test]
    fn other_frames_go_alone_and_in_order() {
        let ui = frame("APRS", true, 0x03, b"\xF0text");
        let frames = [
            i_frame(0, 5),
            i_frame(1, 5),
            ui.clone(),
            ui,
            frame("DL1ABC", true, 0x3F, &[]),
            i_frame(0, 5),
            frame("DL2ABC", true, 0x00, b"\xF0x"),
        ];
        let packets = pack(&frames, &Links::default(), Speed::R600);
        assert_eq!(back(&packets), frames);
        let speeds: Vec<bool> = packets.iter().map(|p| p.speed == Speed::R600).collect();
        assert_eq!(speeds, [false, true, true, false, false, false]);
    }

    #[test]
    fn what_no_packet_can_carry_is_left_out() {
        let lower = frame("dl1abc", true, 0x00, &[]);
        let frames = [vec![1, 2, 3], lower, i_frame(0, 900), i_frame(0, 3)];
        let packets = pack(&frames, &Links::default(), Speed::R300);
        assert_eq!(back(&packets), [i_frame(0, 3)]);
    }

    #[test]
    fn damaged_packets_are_none() {
        let one = [i_frame(0, 20)];
        let two = [i_frame(0, 20), i_frame(1, 20)];
        for frames in [&one[..], &two] {
            let data = pack(frames, &Links::default(), Speed::R300).remove(0).data;
            // (the first byte is not checked in a packet with one frame, what is filled up never)
            let end = data.iter().rposition(|&b| b != 0).expect("bytes");
            for i in 1..=end {
                for bit in 0..8 {
                    let mut d = data.clone();
                    d[i] ^= 1 << bit;
                    assert_eq!(unpack(&d), None, "byte {i}");
                }
            }
        }
        for data in [&[][..], &[0], &[0x1F, 0], &[0x87, 1, 0], &[0xFF; 40]] {
            assert_eq!(unpack(data), None);
        }
    }

    #[test]
    fn the_speed_a_station_asks_for() {
        let mut links = Links::default();
        let ours = i_frame(0, 5);
        // the answer: the stations the other way round
        let mut theirs = ours.clone();
        theirs[..7].copy_from_slice(&ours[7..14]);
        theirs[7..14].copy_from_slice(&ours[..7]);
        let speeds = Speeds { wanted: Speed::R600, advised: Speed::R600 };
        links.heard(&theirs, speeds);
        let send = |links: &Links| pack(std::slice::from_ref(&ours), links, Speed::R300).remove(0);
        let p = send(&links);
        assert_eq!((p.speed, unpack(&p.data).unwrap().1), (Speed::R600, Speed::R600));
        // no answer: slower
        links.sent(std::slice::from_ref(&ours));
        let p = send(&links);
        assert_eq!((p.speed, unpack(&p.data).unwrap().1), (Speed::R300, Speed::R600));
        links.heard(&theirs, speeds);
        assert_eq!(send(&links).speed, Speed::R600);
    }
}
