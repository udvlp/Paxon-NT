//! What still arrives after the own end of a reception: the rest of the file.
//!
//! The sender hears of the abort late (what is under way still comes) or not at all (some
//! programs look for it only after the last byte). The rest is no text: it would fill the
//! console with binary data, and lines of a text file would count as remote commands. A
//! [`Drain`] takes it until the text goes on, the announced bytes are over or nothing has come
//! for [`Limits::quiet`]. The transfer itself has ended by then ([`End::drain`]).

use portable::time::{Duration, Instant};

use crate::autobin::SP_ID;
use crate::common::*;
use crate::didadit::{BLOCK_ABORT, BLOCK_ERR, FEND, MAX_RECEIVE_BUFFER, decode_block};
use crate::yapp::{Packet, next_packet};

/// Bytes a Didadit sender may send beyond the file (block headers, repeated blocks).
const EXTRA: u64 = 64 * 1024;

/// Takes the rest of a file whose reception this side has ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drain {
    rest: Rest,
    /// Bytes that may still be swallowed.
    left: u64,
    quiet: Duration,
    /// When the last packet came (or the drain was first asked).
    last: Option<Instant>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Rest {
    /// The announced bytes, without any framing.
    AutoBin {
        /// The largest packet of the file so far: the sender fills its packets.
        largest: usize,
        /// The file has packets that are no text.
        binary: bool,
        /// The user has written something since: an answer may come.
        asked: bool,
    },
    /// Blocks; the one begun.
    Didadit(Vec<u8>),
    /// Packets; the one begun, and whether data packets have a checksum.
    Yapp(Vec<u8>, bool),
}

/// What a [`Drain`] makes of a packet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drained {
    /// It belonged to the file; the drain goes on.
    More,
    /// Text the user of the other station has typed during the transfer; the drain goes on.
    Typed(Vec<u8>),
    /// The rest of the file is over; these bytes belong to the text stream again.
    Over(Vec<u8>),
}

/// Whether all of `b` can stand in a text.
pub(crate) fn is_text(b: &[u8]) -> bool {
    b.iter().all(|&b| (b >= 0x20 && b != 0x7F) || matches!(b, 7 | b'\t' | b'\n' | b'\r'))
}

/// Whether `b`, received at the start of a block or behind one, can be the start of a block:
/// its type is a small number, low byte first. No text begins so.
fn begins_block(b: &[u8]) -> bool {
    b.first().is_none_or(|&b| b <= 12) && b.get(1).is_none_or(|&b| b == 0)
}

impl Drain {
    /// After an AutoBIN reception with `left` announced bytes still to come.
    pub(crate) fn autobin(left: u64, largest: usize, binary: bool, limits: &Limits) -> Drain {
        let rest = Rest::AutoBin { largest, binary, asked: false };
        Drain { rest, left, quiet: limits.quiet, last: None }
    }

    /// After a Didadit reception with `left` bytes of the file still to come.
    pub(crate) fn didadit(left: u64, limits: &Limits) -> Drain {
        // escaped, a byte may take two
        let left = left.saturating_mul(2).saturating_add(EXTRA);
        Drain { rest: Rest::Didadit(Vec::new()), left, quiet: limits.quiet, last: None }
    }

    /// After the own end of a YAPP transfer with `left` bytes of a file still to come.
    pub(crate) fn yapp(left: u64, checksum: bool, limits: &Limits) -> Drain {
        let rest = Rest::Yapp(Vec::new(), checksum);
        let left = left.saturating_mul(2).saturating_add(EXTRA);
        Drain { rest, left, quiet: limits.quiet, last: None }
    }

    /// A packet received after the end.
    pub fn receive(&mut self, packet: &[u8], now: Instant) -> Drained {
        self.last = Some(now);
        self.take(packet)
    }

    pub(crate) fn take(&mut self, packet: &[u8]) -> Drained {
        match &mut self.rest {
            Rest::AutoBin { largest, binary, asked } => {
                if packet == b"#ABORT#\r" {
                    return Drained::Over(Vec::new());
                }
                if packet.starts_with(SP_ID) && packet.last() == Some(&b'\r') {
                    return Drained::Typed(packet[SP_ID.len()..].to_vec());
                }
                let n = packet.len();
                // A sender that has stopped goes on with text: a packet that is not filled
                // although the file goes on, or an answer in the place of binary data.
                if (n as u64) < self.left
                    && is_text(packet)
                    && (n < *largest || (*asked && *binary))
                {
                    return Drained::Over(packet.to_vec());
                }
                *largest = n.max(*largest);
                *binary |= !is_text(packet);
                let n = (self.left.min(n as u64)) as usize;
                self.left -= n as u64;
                if self.left == 0 { Drained::Over(packet[n..].to_vec()) } else { Drained::More }
            }
            Rest::Didadit(block) => {
                for (i, &b) in packet.iter().enumerate() {
                    if b == FEND {
                        let end = decode_block(block)
                            .is_some_and(|b| matches!(b.id, BLOCK_ERR | BLOCK_ABORT));
                        block.clear();
                        if end {
                            return Drained::Over(packet[i + 1..].to_vec());
                        }
                    } else if self.left == 0 {
                        return Drained::Over(packet[i..].to_vec());
                    } else {
                        // (a longer one is none; its end is waited for all the same)
                        if block.len() < MAX_RECEIVE_BUFFER {
                            block.push(b);
                        }
                        if block.len() <= 2 && !begins_block(block) {
                            let mut text = std::mem::take(block);
                            text.extend_from_slice(&packet[i + 1..]);
                            return Drained::Over(text);
                        }
                    }
                    self.left = self.left.saturating_sub(1);
                }
                Drained::More
            }
            Rest::Yapp(buffer, checksum) => {
                buffer.extend_from_slice(packet);
                self.left = self.left.saturating_sub(packet.len() as u64);
                while let Some(p) = next_packet(buffer, *checksum) {
                    let over = match p {
                        // it has heard of the end, or has ended itself
                        Packet::Ack(5) | Packet::Cancel(_) | Packet::Eot => Vec::new(),
                        Packet::Other(text) => text,
                        _ => continue,
                    };
                    return Drained::Over([over, std::mem::take(buffer)].concat());
                }
                if self.left == 0 {
                    return Drained::Over(std::mem::take(buffer));
                }
                Drained::More
            }
        }
    }

    /// The user writes to the other station meanwhile.
    pub fn user_text(&mut self) {
        if let Rest::AutoBin { asked, .. } = &mut self.rest {
            *asked = true;
        }
    }

    /// Whether nothing more is to be expected: nothing has come for [`Limits::quiet`], or for
    /// three times the link's `frack` (in seconds) if that is longer.
    pub fn is_quiet(&mut self, frack: u32, now: Instant) -> bool {
        let last = *self.last.get_or_insert(now);
        let quiet = self.quiet.max(Duration::from_secs(3 * u64::from(frack)));
        now.saturating_duration_since(last) >= quiet
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::didadit::{BLOCK_DATA, BLOCK_FIN, encode_block};

    const BINARY: [u8; 256] = [0xE5; 256];

    fn autobin(left: u64, binary: bool) -> Drain {
        Drain::autobin(left, 256, binary, &Limits::default())
    }

    #[test]
    fn autobin_takes_the_announced_bytes() {
        let mut d = autobin(600, true);
        assert_eq!(d.take(&BINARY), Drained::More);
        assert_eq!(d.take(b"SP\\-hello\r"), Drained::Typed(b"hello\r".to_vec()));
        assert_eq!(d.take(&BINARY), Drained::More);
        // the last packet holds the rest of the file and the next line
        let mut last = vec![0; 88];
        last.extend_from_slice(b"prompt>\r");
        assert_eq!(d.take(&last), Drained::Over(b"prompt>\r".to_vec()));
        assert_eq!(autobin(600, true).take(b"#ABORT#\r"), Drained::Over(Vec::new()));
    }

    /// A text file is text as well: only a packet that is not filled ends it, not its last.
    #[test]
    fn autobin_ends_with_the_text_of_a_sender_that_has_stopped() {
        let mut d = autobin(100_000, true);
        assert_eq!(d.take(&BINARY), Drained::More);
        assert_eq!(d.take(b"DB0ABC>\r"), Drained::Over(b"DB0ABC>\r".to_vec()));

        let line = [b'x'; 256];
        let mut d = autobin(300, false);
        d.user_text();
        assert_eq!(d.take(&line), Drained::More);
        assert_eq!(d.take(&[b'x'; 44]), Drained::Over(Vec::new()));

        // the answer to what the user has written, in full packets
        let mut d = autobin(100_000, true);
        assert_eq!(d.take(&line), Drained::More);
        d.user_text();
        assert_eq!(d.take(&line), Drained::Over(line.to_vec()));
    }

    #[test]
    fn didadit_takes_blocks_until_text_or_the_end() {
        let data = encode_block(BLOCK_DATA, &[7; 16], &[0xC0; 500]);
        let mut d = Drain::didadit(5000, &Limits::default());
        // the rest of a block begun, then more, in packets
        assert_eq!(d.take(&data[..300]), Drained::More);
        for p in [&data[300..], &data, &encode_block(BLOCK_FIN, &[7; 16], b"")].concat().chunks(256)
        {
            assert_eq!(d.take(p), Drained::More);
        }
        let mut text = d.clone();
        assert_eq!(text.take(b"\rDB0ABC>\r"), Drained::Over(b"\rDB0ABC>\r".to_vec()));
        // a line feed could be the type of a block, two bytes of a text not
        let mut text = d.clone();
        assert_eq!(text.take(b"\n"), Drained::More);
        assert_eq!(text.take(b"next\r"), Drained::Over(b"\nnext\r".to_vec()));
        let mut err = encode_block(BLOCK_ERR, &[7; 16], b"102 MD5 validation error");
        err.extend_from_slice(b"DB0ABC>\r");
        assert_eq!(d.take(&err), Drained::Over(b"DB0ABC>\r".to_vec()));
    }

    /// Whatever arrives, no more than the rest of the file and [`EXTRA`] disappears.
    #[test]
    fn didadit_takes_no_more_than_the_file_may_need() {
        let mut d = Drain::didadit(1000, &Limits::default());
        let mut packet = vec![b'x'; 256];
        packet[..3].copy_from_slice(&[FEND, 4, 0]);
        let n = (0..1000).take_while(|_| d.take(&packet) == Drained::More).count();
        assert_eq!(n, (2000 + EXTRA as usize) / 256);
    }

    /// A sender that goes on without ending its block fills no memory with it.
    #[test]
    fn didadit_keeps_no_more_of_a_block_than_one_can_have() {
        let mut d = Drain::didadit(100 << 20, &Limits::default());
        let packet = vec![b'x'; 256];
        assert_eq!(d.take(&[FEND, 4, 0]), Drained::More);
        for _ in 0..4 * MAX_RECEIVE_BUFFER / 256 {
            assert_eq!(d.take(&packet), Drained::More);
        }
        let Rest::Didadit(block) = &d.rest else { unreachable!() };
        assert_eq!(block.len(), MAX_RECEIVE_BUFFER);
        // the next block is read again
        let mut err = encode_block(BLOCK_ERR, &[7; 16], b"102 MD5 validation error");
        err.extend_from_slice(b"DB0ABC>\r");
        assert_eq!(d.take(&err), Drained::Over(b"DB0ABC>\r".to_vec()));
    }

    #[test]
    fn it_ends_when_nothing_comes() {
        let now = Instant::now();
        let s = Duration::from_secs;
        let mut d = autobin(100_000, true);
        assert!(!d.is_quiet(4, now));
        assert!(!d.is_quiet(4, now + s(11)));
        assert_eq!(d.receive(&BINARY, now + s(11)), Drained::More);
        assert!(!d.is_quiet(4, now + s(22)));
        assert!(!d.is_quiet(10, now + s(40)));
        assert!(d.is_quiet(4, now + s(23)));
        assert!(!autobin(1, true).is_quiet(0, now));
    }
}
