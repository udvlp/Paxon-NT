//! The coding of Robust Packet: the scrambler, the convolutional code with its puncturing and
//! the Viterbi decoder, the interleaver, and the words of the header.

use super::Speed;

/// The bytes a packet has before the coding, by the number in its header; the last number
/// ([`EXTENDED`]) has the length in a second header.
const LENGTHS: [usize; 15] =
    [15, 21, 45, 75, 105, 126, 147, 168, 189, 210, 231, 252, 273, 294, 312];
/// The number of a length that a second header has.
const EXTENDED: usize = 15;
/// The lengths of the second header: from the first in steps, up to the last number.
const EXTENDED_FROM: usize = 345;
const EXTENDED_STEP: usize = 30;
const EXTENDED_LAST: usize = 16;

/// The most bytes of a packet before the coding.
pub(super) const MAX_LENGTH: usize = EXTENDED_FROM + EXTENDED_LAST * EXTENDED_STEP;

/// The bits of a word of the header, and how many symbols it has.
pub(super) const WORD_BITS: usize = 64;

/// The words of the header, first bit lowest: 64 bits each, any two differ in 32 of them.
const WORDS: [u64; 64] = [
    0xacc65ca35c6ac53a,
    0x90fa609f6056f906,
    0x9ff56f906f59f609,
    0xf69c06f906309f60,
    0xf99309f6093f906f,
    0x355fc53ac5f35ca3,
    0x3a50ca35cafc53ac,
    0x5c36ac53ac9a35ca,
    0xacc6a35ca395c53a,
    0x90fa9f609fa9f906,
    0x9ff5906f90a6f609,
    0xf69cf906f9cf9f60,
    0xf993f609f6c0906f,
    0x355f3ac53a0c5ca3,
    0x3a5035ca350353ac,
    0x5c3653ac536535ca,
    0x53395ca3a395c53a,
    0x6f05609f9fa9f906,
    0x600a6f9090a6f609,
    0x096306f9f9cf9f60,
    0x066c09f6f6c0906f,
    0xcaa0c53a3a0c5ca3,
    0xc5afca35350353ac,
    0xa3c9ac53536535ca,
    0xac395c5ca36a3a3a,
    0x900560609f560606,
    0x9f0a6f6f90590909,
    0xf6630606f9306060,
    0xf96c0909f63f6f6f,
    0x35a0c5c53af3a3a3,
    0x3aafcaca35fcacac,
    0x5cc9acac539acaca,
    0x53c6a3a3a36a3a3a,
    0x6ffa9f9f9f560606,
    0x60f5909090590909,
    0x099cf9f9f9306060,
    0x0693f6f6f63f6f6f,
    0xca5f3a3a3af3a3a3,
    0xc550353535fcacac,
    0xa3365353539acaca,
    0x53c65c5ca36ac5c5,
    0x6ffa60609f56f9f9,
    0x60f56f6f9059f6f6,
    0x099c0606f9309f9f,
    0x06930909f63f9090,
    0xca5fc5c53af35c5c,
    0xc550caca35fc5353,
    0xa336acac539a3535,
    0xac39a3a3a36ac5c5,
    0x90059f9f9f56f9f9,
    0x9f0a90909059f6f6,
    0xf663f9f9f9309f9f,
    0xf96cf6f6f63f9090,
    0x35a03a3a3af35c5c,
    0x3aaf353535fc5353,
    0x5cc95353539a3535,
    0xacc65ca3a3953ac5,
    0x90fa609f9fa906f9,
    0x9ff56f9090a609f6,
    0xf69c06f9f9cf609f,
    0xf99309f6f6c06f90,
    0x355fc53a3a0ca35c,
    0x3a50ca353503ac53,
    0x5c36ac535365ca35,
];

/// The two bits of the generators of the convolutional code (constraint length 9), the newest
/// bit lowest.
pub(super) const GENERATORS: [u16; 2] = [0x1EB, 0x171];
/// The states of the code.
pub(super) const STATES: usize = 256;

/// What the header of a packet says: how its data go, and how many bytes they have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Header {
    pub speed: Speed,
    /// The bytes before the coding; None: a second header says it.
    pub length: Option<usize>,
}

/// The length of a packet with at least `n` bytes; None: too many.
pub(super) fn fitting_length(n: usize) -> Option<usize> {
    let extended = (0..=EXTENDED_LAST).map(|i| EXTENDED_FROM + i * EXTENDED_STEP);
    LENGTHS.into_iter().chain(extended).find(|&l| l >= n)
}

/// The words of the header for a packet of `length` (one of [`fitting_length`]).
pub(super) fn header_words(speed: Speed, length: usize) -> Vec<u64> {
    let first = |number: usize| WORDS[number * 4 + usize::from(speed == Speed::R600)];
    match LENGTHS.iter().position(|&l| l == length) {
        Some(i) => vec![first(i)],
        None => {
            let i = length.saturating_sub(EXTENDED_FROM) / EXTENDED_STEP;
            vec![first(EXTENDED), WORDS[i.min(EXTENDED_LAST)]]
        }
    }
}

/// The word that fits `soft` best (positive: the bit is 0): its number, and how well it does,
/// 0..1.
pub(super) fn best_word(soft: &[f32; WORD_BITS]) -> (usize, f32) {
    let sum: f32 = soft.iter().map(|x| x.abs()).sum();
    let fit = |w: u64| -> f32 {
        soft.iter().enumerate().map(|(i, &x)| if w >> i & 1 == 1 { -x } else { x }).sum()
    };
    let mut best = (0, f32::MIN);
    for (i, &w) in WORDS.iter().enumerate() {
        let f = fit(w);
        if f > best.1 {
            best = (i, f);
        }
    }
    (best.0, best.1 / sum.max(f32::MIN_POSITIVE))
}

/// The bit `i` of the word `number`.
pub(super) fn word_bit(number: usize, i: usize) -> bool {
    WORDS[number] >> i & 1 == 1
}

/// What the word `number` says as the first header; None: no packet has it.
pub(super) fn first_header(number: usize) -> Option<Header> {
    let speed = match number & 3 {
        0 => Speed::R300,
        1 => Speed::R600,
        _ => return None,
    };
    Some(Header { speed, length: LENGTHS.get(number >> 2).copied() })
}

/// The length that the word `number` gives as the second header; None: no packet has it.
pub(super) fn second_header(number: usize) -> Option<usize> {
    (number <= EXTENDED_LAST).then_some(EXTENDED_FROM + number * EXTENDED_STEP)
}

/// The bytes of the scrambler: a register of nine bits, x^9 + x^4 + 1, from 1.
pub(super) fn scrambler() -> impl Iterator<Item = u8> {
    let mut reg = 1u16;
    std::iter::repeat_with(move || {
        for _ in 0..8 {
            reg = reg >> 1 | (reg ^ reg >> 4) << 8 & 0x100;
        }
        reg as u8
    })
}

/// The preamble: the first bytes of the scrambler.
pub(super) fn preamble() -> u64 {
    scrambler().take(8).enumerate().fold(0, |w, (i, b)| w | u64::from(b) << (8 * i))
}

/// Scrambles `data` and takes it back again.
fn scramble(data: &mut [u8]) {
    data.iter_mut().zip(scrambler()).for_each(|(d, s)| *d ^= s);
}

fn parity(x: u16) -> bool {
    x.count_ones() % 2 == 1
}

/// The bits of the convolutional code: two for each of `data`, lowest first.
pub(super) fn convolve(data: &[u8]) -> Vec<bool> {
    let mut reg = 0u16;
    let mut out = Vec::with_capacity(data.len() * 16);
    for &byte in data {
        for i in 0..8 {
            reg = (reg << 1 | u16::from(byte >> i & 1)) & 0x1FF;
            out.extend(GENERATORS.map(|g| parity(reg & g)));
        }
    }
    out
}

/// Whether the bit `i` of the convolutional code goes on the air: at the higher speed the second
/// of three does not.
fn is_sent(speed: Speed, i: usize) -> bool {
    speed == Speed::R300 || i % 3 != 1
}

/// The bits on the air of a packet of `length` bytes before the coding.
pub(super) fn coded_bits(speed: Speed, length: usize) -> usize {
    match speed {
        Speed::R300 => length * 16,
        Speed::R600 => length * 16 * 2 / 3,
    }
}

/// A step of a shift register of `bits` bits with the feedback `taps`.
fn step(reg: u16, bits: u32, taps: u16) -> u16 {
    (reg << 1 | u16::from(parity(reg & taps))) & ((1u32 << bits) - 1) as u16
}

/// Where the interleaver puts each of `n` bits.
fn interleaver(n: usize) -> Vec<usize> {
    let (bits, taps) = match n {
        ..1024 => (10, 0x204),
        1024..4096 => (12, 0x829),
        4096..8192 => (13, 0x100D),
        _ => (15, 0x4001),
    };
    // small numbers follow each other in the register: a second one mixes them
    let mut small = [0usize; 64];
    let mut reg = 30;
    for s in &mut small[1..] {
        reg = step(reg, 6, 0x21);
        *s = usize::from(reg);
    }
    let mut reg = 1;
    let mut places = Vec::with_capacity(n);
    places.push(0);
    while places.len() < n {
        reg = step(reg, bits, taps);
        let r = usize::from(reg);
        if r < n {
            places.push(small.get(r).copied().unwrap_or(r));
        }
    }
    places
}

/// Codes `data` (filled up to one of [`fitting_length`], its last byte 0): the bits in the order
/// in which they go on the air.
pub(super) fn encode(speed: Speed, mut data: Vec<u8>) -> Vec<bool> {
    // the last byte brings the code back to its first state
    let end = data.len().saturating_sub(1);
    scramble(&mut data[..end]);
    let bits = convolve(&data).into_iter().enumerate();
    let sent: Vec<bool> = bits.filter(|&(i, _)| is_sent(speed, i)).map(|(_, b)| b).collect();
    let mut out = vec![false; sent.len()];
    for (bit, place) in sent.iter().zip(interleaver(sent.len())) {
        out[place] = *bit;
    }
    out
}

/// Where each bit of the convolutional code of a packet of `length` bytes is on the air; None:
/// it is not sent.
pub(super) fn places(speed: Speed, length: usize) -> Vec<Option<usize>> {
    let mut places = interleaver(coded_bits(speed, length)).into_iter();
    (0..length * 16).map(|i| if is_sent(speed, i) { places.next() } else { None }).collect()
}

/// Data decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Decoded {
    pub data: Vec<u8>,
    /// The bytes with bits that came wrong.
    pub corrected: usize,
}

/// Decodes the bits on the air of a packet of `length` bytes (positive: the bit is 0).
pub(super) fn decode(speed: Speed, length: usize, air: &[f32]) -> Decoded {
    // a bit that was not sent says nothing
    let bit = |place: Option<usize>| place.and_then(|p| air.get(p)).copied().unwrap_or(0.0);
    let soft: Vec<f32> = places(speed, length).into_iter().map(bit).collect();
    let data = viterbi(&soft);
    let corrected = corrected(&soft, &convolve(&data));
    Decoded { data: unscramble(data), corrected }
}

/// The bytes with bits that came otherwise than `sent`, the bits of the convolutional code.
pub(super) fn corrected(soft: &[f32], sent: &[bool]) -> usize {
    let wrong = |(&bit, &x): (&bool, &f32)| if bit { x > 0.0 } else { x < 0.0 };
    sent.chunks(16).zip(soft.chunks(16)).filter(|(b, s)| b.iter().zip(*s).any(wrong)).count()
}

/// The bytes of a packet from those that were coded.
pub(super) fn unscramble(mut data: Vec<u8>) -> Vec<u8> {
    let end = data.len().saturating_sub(1);
    scramble(&mut data[..end]);
    data
}

/// The most likely bytes for the bits of the convolutional code, which ends in the state it
/// begins with.
fn viterbi(soft: &[f32]) -> Vec<u8> {
    // the state is the last eight bits, the newest lowest; it comes from two states, whose
    // oldest bit has gone out of it
    let bits_into = |state: usize, oldest: usize| {
        GENERATORS.map(|g| if parity((oldest << 8 | state) as u16 & g) { -1.0f32 } else { 1.0 })
    };
    let branches: Vec<[[f32; 2]; 2]> =
        (0..STATES).map(|s| [bits_into(s, 0), bits_into(s, 1)]).collect();
    let mut metric = [f32::MIN / 2.0; STATES];
    metric[0] = 0.0;
    // per step and state, whether it came from the state with the oldest bit set
    let mut from: Vec<[u64; STATES / 64]> = Vec::with_capacity(soft.len() / 2);
    for &[a, b] in soft.as_chunks::<2>().0 {
        let mut next = [0.0f32; STATES];
        let mut came = [0u64; STATES / 64];
        for (s, branch) in branches.iter().enumerate() {
            let zero = metric[s >> 1] + a * branch[0][0] + b * branch[0][1];
            let one = metric[s >> 1 | 0x80] + a * branch[1][0] + b * branch[1][1];
            next[s] = zero.max(one);
            came[s / 64] |= u64::from(one > zero) << (s % 64);
        }
        metric = next;
        from.push(came);
    }
    let mut data = vec![0u8; from.len() / 8];
    let mut state = 0usize;
    for (i, came) in from.iter().enumerate().rev() {
        if let Some(byte) = data.get_mut(i / 8) {
            *byte |= ((state & 1) as u8) << (i % 8);
        }
        state = state >> 1 | ((came[state / 64] >> (state % 64) & 1) as usize) << 7;
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_orthogonal() {
        for (i, a) in WORDS.iter().enumerate() {
            for b in &WORDS[i + 1..] {
                assert_eq!((a ^ b).count_ones(), 32);
            }
        }
    }

    #[test]
    fn the_scrambler_begins_as_the_preamble() {
        assert_eq!(scrambler().take(3).collect::<Vec<_>>(), [0x42, 0x0C, 0x39]);
        // it repeats after 511 bits
        let s: Vec<u8> = scrambler().take(1022).collect();
        assert_eq!(s[..511], s[511..]);
    }

    #[test]
    fn the_interleaver_has_every_place_once() {
        for speed in [Speed::R300, Speed::R600] {
            for n in (0..=MAX_LENGTH).filter(|&n| fitting_length(n) == Some(n)) {
                let mut places = interleaver(coded_bits(speed, n));
                assert_eq!(places[0], 0);
                places.sort_unstable();
                assert!(places.iter().copied().eq(0..coded_bits(speed, n)), "{speed:?} {n}");
            }
        }
    }

    #[test]
    fn lengths_and_their_headers() {
        assert_eq!(fitting_length(1), Some(15));
        assert_eq!(fitting_length(313), Some(345));
        assert_eq!(fitting_length(346), Some(375));
        assert_eq!(fitting_length(MAX_LENGTH + 1), None);
        for speed in [Speed::R300, Speed::R600] {
            for n in (0..=MAX_LENGTH).filter(|&n| fitting_length(n) == Some(n)) {
                let number = |w: u64| {
                    let soft = std::array::from_fn(|i| if w >> i & 1 == 1 { -1.0 } else { 1.0 });
                    let (number, fit) = best_word(&soft);
                    assert_eq!(fit, 1.0);
                    number
                };
                let words = header_words(speed, n);
                let first = first_header(number(words[0])).expect("header");
                assert_eq!(first.speed, speed);
                let length = first.length.or_else(|| second_header(number(words[1])));
                assert_eq!(length, Some(n));
            }
        }
        assert_eq!(first_header(2), None);
        assert_eq!(second_header(17), None);
    }

    #[test]
    fn wrong_bits_are_corrected() {
        for (speed, wrong) in [(Speed::R300, 20), (Speed::R600, 5)] {
            let mut data: Vec<u8> = (0..105).map(|i| (i * 37 + 11) as u8).collect();
            data[104] = 0;
            let air = encode(speed, data.clone());
            assert_eq!(air.len(), coded_bits(speed, 105));
            let mut soft: Vec<f32> = air.iter().map(|&b| if b { -1.0 } else { 1.0 }).collect();
            let whole = decode(speed, 105, &soft);
            assert_eq!(whole, Decoded { data: data.clone(), corrected: 0 });
            // a burst: the interleaver spreads it
            soft[300..300 + wrong].iter_mut().for_each(|x| *x = -*x);
            let got = decode(speed, 105, &soft);
            assert_eq!(got.data, data, "{speed:?}");
            assert!((1..=wrong).contains(&got.corrected), "{speed:?}: {}", got.corrected);
        }
    }
}
