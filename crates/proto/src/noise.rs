//! Noise `NNpsk0` (X25519, ChaCha20-Poly1305, BLAKE2s) with a key both sides know beforehand.
//! A message longer than a Noise message is sealed in pieces of [`PIECE`] bytes.

use std::fmt;
use std::sync::Arc;

use snow::{Builder, HandshakeState, StatelessTransportState};

use crate::Error;

pub const PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s";

/// The longest Noise message, and the tag each one carries.
const NOISE_MAX: usize = 65535;
const TAG: usize = 16;
/// The longest plain piece of a message.
pub const PIECE: usize = NOISE_MAX - TAG;

/// The characters of a short key: a–z0–9 without l and o, which look like 1 and 0 (read as
/// those).
const ALPHABET: &[u8; 34] = b"abcdefghijkmnpqrstuvwxyz0123456789";
/// The length of a short key (5.09 bits each: 127 bits), and of its groups in its text.
pub const SHORT_LEN: usize = 25;
const GROUP: usize = 5;

/// A client's key, shared with the core beforehand: 25 characters a–z0–9 without l and o
/// (shown in five groups of five), from whose text the 32 bytes of Noise's PSK are derived ([`Key::psk_of`]),
/// or 32 bytes given as such (64 hex digits: the keys made before, and the relay's seed).
#[derive(Clone, PartialEq, Eq)]
pub struct Key {
    psk: [u8; 32],
    short: Option<[u8; SHORT_LEN]>,
}

impl Key {
    /// 32 bytes as the key; their text is hex.
    pub fn from_bytes(bytes: [u8; 32]) -> Key {
        Key { psk: bytes, short: None }
    }

    /// A new short key from the system's random numbers, each character equally likely.
    pub fn generate() -> Result<Key, getrandom::Error> {
        let mut short = [0; SHORT_LEN];
        let mut n = 0;
        while n < SHORT_LEN {
            let mut random = [0u8; 64];
            getrandom::fill(&mut random)?;
            // 238 = 7 × 34: the bytes above it would favour the first characters
            for b in random.into_iter().filter(|&b| b < 238) {
                if n < SHORT_LEN {
                    short[n] = ALPHABET[(b % 34) as usize];
                    n += 1;
                }
            }
        }
        Ok(Key::of_short(short))
    }

    fn of_short(short: [u8; SHORT_LEN]) -> Key {
        Key { psk: Key::psk_of(&short), short: Some(short) }
    }

    /// The PSK of a short key: BLAKE2s-256 of a fixed label and its 25 characters.
    fn psk_of(short: &[u8; SHORT_LEN]) -> [u8; 32] {
        use blake2::{Blake2s256, Digest};
        let mut h = Blake2s256::new();
        h.update(b"Paxon NT key 1\0");
        h.update(short);
        h.finalize().into()
    }

    /// The 32 bytes Noise uses (the PSK).
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.psk
    }

    /// The key as text to pass on: a short key in groups of five characters
    /// (`abcde-fghij-…`), one of 32 bytes as 64 hex digits in groups of eight.
    pub fn to_text(&self) -> String {
        let groups: Vec<String> = match &self.short {
            Some(short) => {
                short.chunks(GROUP).map(|c| c.iter().map(|&b| b as char).collect()).collect()
            }
            None => {
                self.psk.chunks(4).map(|c| c.iter().map(|b| format!("{b:02x}")).collect()).collect()
            }
        };
        groups.join("-")
    }

    /// A key from its text: 25 characters a–z0–9 (l and o read as 1 and 0) or 64 hex digits,
    /// in either case; spaces and dashes between them do not count.
    pub fn from_text(text: &str) -> Option<Key> {
        let chars: Vec<u8> = text
            .chars()
            .filter(|c| !matches!(c, ' ' | '-' | '\t'))
            .map(|c| c.is_ascii_alphanumeric().then(|| c.to_ascii_lowercase() as u8))
            .collect::<Option<_>>()?;
        match chars.len() {
            SHORT_LEN => {
                let short = chars.into_iter().map(|b| match b {
                    b'l' => b'1',
                    b'o' => b'0',
                    b => b,
                });
                Some(Key::of_short(short.collect::<Vec<u8>>().try_into().ok()?))
            }
            64 => {
                let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
                let bytes: Vec<u8> = chars
                    .chunks(2)
                    .map(|p| Some(digit(p[0])? << 4 | digit(p[1])?))
                    .collect::<Option<_>>()?;
                Some(Key::from_bytes(bytes.try_into().ok()?))
            }
            _ => None,
        }
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(…)")
    }
}

fn builder<'a>(key: &'a Key, prolog: &'a [u8]) -> Result<Builder<'a>, Error> {
    let params = PATTERN.parse().map_err(|_| Error::Crypto)?;
    let b = Builder::new(params);
    let b = b.psk(0, key.as_bytes()).map_err(|_| Error::Crypto)?;
    b.prologue(prolog).map_err(|_| Error::Crypto)
}

/// The client's side of the handshake.
pub struct Initiator(HandshakeState);

impl Initiator {
    /// Starts it: the first handshake message, to send.
    pub fn start(key: &Key, prolog: &[u8]) -> Result<(Initiator, Vec<u8>), Error> {
        let mut hs = builder(key, prolog)?.build_initiator().map_err(|_| Error::Crypto)?;
        let mut first = vec![0; NOISE_MAX];
        let n = hs.write_message(&[], &mut first).map_err(|_| Error::Crypto)?;
        first.truncate(n);
        Ok((Initiator(hs), first))
    }

    /// Ends it with the core's answer.
    pub fn finish(mut self, answer: &[u8]) -> Result<Session, Error> {
        let mut buf = vec![0; NOISE_MAX];
        self.0.read_message(answer, &mut buf).map_err(|_| Error::Crypto)?;
        Session::of(self.0)
    }
}

/// The core's side: the session and the answer to send, for the client's first message.
pub fn respond(key: &Key, prolog: &[u8], first: &[u8]) -> Result<(Session, Vec<u8>), Error> {
    let mut hs = builder(key, prolog)?.build_responder().map_err(|_| Error::Crypto)?;
    let mut buf = vec![0; NOISE_MAX];
    hs.read_message(first, &mut buf).map_err(|_| Error::Crypto)?;
    let n = hs.write_message(&[], &mut buf).map_err(|_| Error::Crypto)?;
    buf.truncate(n);
    Ok((Session::of(hs)?, buf))
}

/// Both directions of an encrypted connection.
pub struct Session {
    pub sealer: Sealer,
    pub opener: Opener,
}

impl Session {
    fn of(hs: HandshakeState) -> Result<Session, Error> {
        let state = Arc::new(hs.into_stateless_transport_mode().map_err(|_| Error::Crypto)?);
        Ok(Session {
            sealer: Sealer { state: state.clone(), nonce: 0 },
            opener: Opener { state, nonce: 0 },
        })
    }
}

/// Encrypts the messages one side sends, in order.
pub struct Sealer {
    state: Arc<StatelessTransportState>,
    nonce: u64,
}

impl Sealer {
    pub fn seal(&mut self, plain: &[u8]) -> Result<Vec<u8>, Error> {
        let mut out = Vec::with_capacity(plain.len() + TAG * (1 + plain.len() / PIECE));
        let mut buf = vec![0; NOISE_MAX];
        let mut pieces = plain.chunks(PIECE).peekable();
        if pieces.peek().is_none() {
            // an empty message is one empty piece
            let n =
                self.state.write_message(self.nonce, &[], &mut buf).map_err(|_| Error::Crypto)?;
            self.nonce += 1;
            out.extend_from_slice(&buf[..n]);
        }
        for p in pieces {
            let n = self.state.write_message(self.nonce, p, &mut buf).map_err(|_| Error::Crypto)?;
            self.nonce += 1;
            out.extend_from_slice(&buf[..n]);
        }
        Ok(out)
    }
}

/// Decrypts the messages the other side sent, in order.
pub struct Opener {
    state: Arc<StatelessTransportState>,
    nonce: u64,
}

impl Opener {
    pub fn open(&mut self, sealed: &[u8]) -> Result<Vec<u8>, Error> {
        if sealed.is_empty() {
            return Err(Error::Crypto);
        }
        let mut out = Vec::with_capacity(sealed.len());
        let mut buf = vec![0; NOISE_MAX];
        for p in sealed.chunks(NOISE_MAX) {
            let n = self.state.read_message(self.nonce, p, &mut buf).map_err(|_| Error::Crypto)?;
            self.nonce += 1;
            out.extend_from_slice(&buf[..n]);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(a: &Key, b: &Key, prolog_b: &[u8]) -> Result<(Session, Session), Error> {
        let (i, first) = Initiator::start(a, b"prolog")?;
        let (core, answer) = respond(b, prolog_b, &first)?;
        Ok((i.finish(&answer)?, core))
    }

    #[test]
    fn a_key_goes_through_its_text() {
        let key = Key::from_bytes(core::array::from_fn(|i| i as u8 * 7));
        let text = key.to_text();
        assert_eq!(text.len(), 64 + 7);
        assert!(text.starts_with("00070e15-"));
        assert_eq!(Key::from_text(&text), Some(key.clone()));
        assert_eq!(Key::from_text(&text.to_uppercase().replace('-', " ")), Some(key));
        assert_eq!(Key::from_text("00ff"), None);
        assert_eq!(Key::from_text(&"x".repeat(64)), None);
    }

    /// A short key: 25 characters a–z0–9 without l and o in five groups, read back in either
    /// case, with other separators and with l and o for 1 and 0; its PSK is fixed by its
    /// characters.
    #[test]
    fn a_short_key_goes_through_its_text() {
        let key = Key::generate().unwrap();
        let text = key.to_text();
        assert_eq!(text.len(), 29, "{text}");
        let groups: Vec<&str> = text.split('-').collect();
        assert_eq!(groups.len(), 5);
        assert!(groups.iter().all(|g| g.len() == 5 && g.bytes().all(|b| ALPHABET.contains(&b))));
        assert!((0..50).all(|_| !Key::generate().unwrap().to_text().contains(['l', 'o'])));
        assert_eq!(Key::from_text(&text), Some(key.clone()));
        assert_eq!(Key::from_text(&text.to_uppercase().replace('-', " ")), Some(key.clone()));
        assert_ne!(Key::generate().unwrap(), key);
        // the derivation is part of the protocol: a key's PSK never changes
        let fixed = Key::from_text("abcde-fghij-k1mn0-pqrst-uvwxy").unwrap();
        assert_eq!(fixed.to_text(), "abcde-fghij-k1mn0-pqrst-uvwxy");
        assert_eq!(Key::from_text("ABCDE FGHIJ KLMNO PQRST UVWXY"), Some(fixed.clone()));
        let psk: String = fixed.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
        // BLAKE2s-256 of "Paxon NT key 1\0abcdefghijk1mn0pqrstuvwxy" (Python's hashlib)
        assert_eq!(psk, "da995247c6d14b6f3656363a8a3acabe2d59eb78e6511ad0635b5fbbd7f5af3f");
        // a character too many or too few, or one that is not a–z0–9
        assert_eq!(Key::from_text("abcde-fghij-k1mn0-pqrst-uvwxyz"), None);
        assert_eq!(Key::from_text("abcde-fghij-k1mn0-pqrst-uvwx"), None);
        assert_eq!(Key::from_text("abcde-fghij-k1mn0-pqrst-uvwx_"), None);
        assert_eq!(Key::from_text("abcde-fghij-k1mn0-pqrst-uvwxä"), None);
        // short keys seal as the 32-byte ones do
        let (mut a, mut b) = pair(&key, &key, b"prolog").unwrap();
        let sealed = a.sealer.seal(b"hello").unwrap();
        assert_eq!(b.opener.open(&sealed).unwrap(), b"hello");
    }

    #[test]
    fn both_sides_read_what_the_other_sealed() {
        let key = Key::from_bytes([7; 32]);
        let (mut client, mut core) = pair(&key, &key, b"prolog").unwrap();
        let long: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
        for m in [b"hello".to_vec(), vec![], long, vec![1; PIECE], vec![2; PIECE + 1]] {
            let sealed = client.sealer.seal(&m).unwrap();
            assert_eq!(core.opener.open(&sealed).unwrap(), m);
            let sealed = core.sealer.seal(&m).unwrap();
            assert_eq!(client.opener.open(&sealed).unwrap(), m);
        }
    }

    #[test]
    fn another_key_or_prolog_fails_and_so_does_changed_data() {
        let key = Key::from_bytes([7; 32]);
        assert!(pair(&key, &Key::from_bytes([8; 32]), b"prolog").is_err());
        assert!(pair(&key, &key, b"other").is_err());
        let (mut client, mut core) = pair(&key, &key, b"prolog").unwrap();
        let mut sealed = client.sealer.seal(b"hello").unwrap();
        sealed[2] ^= 1;
        assert!(matches!(core.opener.open(&sealed), Err(Error::Crypto)));
    }
}
