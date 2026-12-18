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

/// A client's key (32 bytes), shared with the core beforehand.
#[derive(Clone, PartialEq, Eq)]
pub struct Key([u8; 32]);

impl Key {
    pub fn from_bytes(bytes: [u8; 32]) -> Key {
        Key(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The key as text to pass on: 64 hex digits in groups of eight.
    pub fn to_text(&self) -> String {
        let hex: Vec<String> =
            self.0.chunks(4).map(|c| c.iter().map(|b| format!("{b:02x}")).collect()).collect();
        hex.join("-")
    }

    /// A key from its text; spaces and dashes between the digits do not count.
    pub fn from_text(text: &str) -> Option<Key> {
        let digits: Vec<u8> = text
            .chars()
            .filter(|c| !matches!(c, ' ' | '-' | '\t'))
            .map(|c| c.to_digit(16).map(|d| d as u8))
            .collect::<Option<_>>()?;
        let bytes: Vec<u8> =
            digits.chunks(2).map(|p| p[0] << 4 | p.get(1).copied().unwrap_or(0xff)).collect();
        if digits.len() != 64 {
            return None;
        }
        Some(Key(bytes.try_into().ok()?))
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
