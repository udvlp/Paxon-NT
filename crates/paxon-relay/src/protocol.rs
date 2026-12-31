//! The relay's own protocol, independent of `proto::VERSION`: how a core logs in and opens a
//! data connection, and how a client asks for its core. Everything here is sans-I/O; it builds
//! without the server (and for wasm32-unknown-unknown).
//!
//! All connections are WebSockets with binary messages; the relay's messages are CBOR maps
//! tagged with `t`, as the messages of `proto` are.
//!
//! 1. The core holds a control connection on [`CORE_PATH`]: the relay sends
//!    [`FromRelay::Challenge`], the core answers [`ToRelay::Login`] (its public key, the
//!    challenge signed, the hashes of its client tickets), the relay [`FromRelay::LoggedIn`].
//!    Later the core sends [`ToRelay::Tickets`] when its clients change; the relay sends
//!    [`FromRelay::Incoming`] for every client that asks for the core. WebSocket pings keep the
//!    connection alive (the core pings every 25 s).
//! 2. A client connects [`connect_path`] and sends [`ToRelay::Connect`] with its [`Ticket`].
//! 3. For an `Incoming` the core opens [`session_path`]: [`FromRelay::Challenge`], then
//!    [`ToRelay::Accept`] (the session and the challenge signed).
//! 4. Both sides get [`FromRelay::Ready`]; from then on the relay passes every binary message
//!    through unchanged (prelude, Noise and messages of `proto`, as a stream of bytes cut into
//!    messages of at most `max_frame` bytes) until one side goes; the other is closed with
//!    [`close::PEER_GONE`].
//!
//! A refusal is [`FromRelay::Refused`], after which the relay closes the connection.
//!
//! Core and client name their program ([`Program`]), a release build with a [`Seal`]; an older
//! one does not. The relay turns nobody away for it.
//!
//! A relay with access to a push service says so in [`FromRelay::LoggedIn`]; the core then
//! sends [`ToRelay::Notify`] on its control connection for an app that is not connected. The
//! content is encrypted with a key of the client ([`push_key`]): the relay and the push
//! services see ciphertext only. The core keeps the device tokens, the relay none.

use std::fmt;
use std::str::FromStr;

use data_encoding::{BASE32_NOPAD, Encoding, HEXLOWER_PERMISSIVE};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The version of the relay's protocol; a peer names its own in its first message, the relay
/// its own in [`FromRelay::Challenge`].
pub const VERSION: u16 = 1;

/// The longest binary message the relay passes on unless it is set up otherwise.
pub const MAX_FRAME: usize = 64 * 1024;

/// The longest encrypted content of a notification (the push services take 4096 bytes in all,
/// Base64 included).
pub const MAX_PUSH: usize = 2048;

/// The path of the core's control connection.
pub const CORE_PATH: &str = "/core";

/// The path a client connects to for the core `core`.
pub fn connect_path(core: &CoreId) -> String {
    format!("/connect/{core}")
}

/// The path of a data connection the core opens for `session`.
pub fn session_path(session: &SessionId) -> String {
    format!("/session/{session}")
}

/// Close codes of the relay (WebSocket close frames).
pub mod close {
    /// The other side of the session has gone.
    pub const PEER_GONE: u16 = 4000;
    /// Nothing passed for too long.
    pub const IDLE: u16 = 4001;
    /// The core's data for the day are used up.
    pub const QUOTA: u16 = 4002;
    /// The core no longer knows the client's ticket.
    pub const REVOKED: u16 = 4003;
    /// The core has logged in again on another control connection.
    pub const REPLACED: u16 = 4004;
    /// A message the relay did not expect.
    pub const PROTOCOL: u16 = 4005;
}

/// Base32 (RFC 4648) in lower case without padding; read in either case.
fn base32() -> Encoding {
    let mut spec = BASE32_NOPAD.specification();
    spec.symbols = "abcdefghijklmnopqrstuvwxyz234567".into();
    spec.translate.from = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".into();
    spec.translate.to = "abcdefghijklmnopqrstuvwxyz".into();
    spec.encoding().expect("base32 specification")
}

fn parse_16(text: &str) -> Option<[u8; 16]> {
    let bytes = base32().decode(text.as_bytes()).ok()?;
    bytes.try_into().ok()
}

/// A core's name at the relay: the first 16 bytes of SHA-256 of its public key, 26 characters
/// of Base32.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CoreId([u8; 16]);

impl CoreId {
    /// The ID of the core with the public key `key`.
    pub fn of(key: &[u8; 32]) -> CoreId {
        let hash = Sha256::digest(key);
        let mut id = [0; 16];
        id.copy_from_slice(&hash[..16]);
        CoreId(id)
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// The first characters, for the log.
    pub fn short(&self) -> String {
        self.to_string()[..6].to_string()
    }
}

impl fmt::Display for CoreId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&base32().encode(&self.0))
    }
}

impl fmt::Debug for CoreId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CoreId({self})")
    }
}

impl FromStr for CoreId {
    type Err = ();

    fn from_str(s: &str) -> Result<CoreId, ()> {
        parse_16(s).map(CoreId).ok_or(())
    }
}

/// A session at the relay: 16 random bytes, 26 characters of Base32 in the path.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SessionId(#[serde(with = "serde_bytes")] [u8; 16]);

impl SessionId {
    pub fn from_bytes(bytes: [u8; 16]) -> SessionId {
        SessionId(bytes)
    }

    /// A new session ID from the system's random numbers.
    pub fn random() -> SessionId {
        let mut b = [0; 16];
        getrandom::fill(&mut b).expect("random numbers");
        SessionId(b)
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// The first characters, for the log.
    pub fn short(&self) -> String {
        self.to_string()[..6].to_string()
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&base32().encode(&self.0))
    }
}

impl fmt::Debug for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SessionId({self})")
    }
}

impl FromStr for SessionId {
    type Err = ();

    fn from_str(s: &str) -> Result<SessionId, ()> {
        parse_16(s).map(SessionId).ok_or(())
    }
}

/// What a client shows the relay to reach its core: `HMAC-SHA256(client key,
/// "paxon-relay-ticket")`. It tells nothing about the key itself.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Ticket(#[serde(with = "serde_bytes")] [u8; 32]);

impl Ticket {
    /// The ticket of the client key `key` (the 32 bytes of `proto::Key`).
    pub fn of(key: &[u8; 32]) -> Ticket {
        let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes any key length");
        mac.update(b"paxon-relay-ticket");
        Ticket(mac.finalize().into_bytes().into())
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Ticket {
        Ticket(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// What the core tells the relay instead of the ticket.
    pub fn hash(&self) -> TicketHash {
        TicketHash(Sha256::digest(self.0).into())
    }
}

impl fmt::Debug for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Ticket(…)")
    }
}

/// The key of the notifications of a client (AES-256-GCM): `HMAC-SHA256(client key,
/// "paxon-push")`. A phone keeps it apart from the client key, for the part of the app that
/// shows notifications while the app itself does not run; it opens nothing else.
pub fn push_key(key: &[u8; 32]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes any key length");
    mac.update(b"paxon-push");
    mac.finalize().into_bytes().into()
}

/// SHA-256 of a [`Ticket`]: the relay knows only these.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TicketHash(#[serde(with = "serde_bytes")] [u8; 32]);

impl TicketHash {
    pub fn from_bytes(bytes: [u8; 32]) -> TicketHash {
        TicketHash(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for TicketHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TicketHash(…)")
    }
}

/// The key the builds of a release have and the relay knows: with it they seal the name of
/// their program. It lies in every released program, so whoever takes it out of one can seal
/// too: it tells builds apart, it protects nothing.
#[derive(Clone, PartialEq, Eq)]
pub struct BuildKey([u8; 32]);

impl BuildKey {
    /// Reads the key: 64 hexadecimal digits.
    pub fn parse(text: &str) -> Option<BuildKey> {
        let bytes = HEXLOWER_PERMISSIVE.decode(text.trim().as_bytes()).ok()?;
        bytes.try_into().ok().map(BuildKey)
    }
}

impl fmt::Debug for BuildKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BuildKey(…)")
    }
}

/// What a [`Seal`] is made for: it holds for this login or this client at this core only, so
/// that one seen elsewhere is of no use.
#[derive(Clone, Copy, Debug)]
pub enum Bound<'a> {
    /// The login of the core with the public key `key` for the challenge `nonce`.
    Login { key: &'a [u8; 32], nonce: &'a Nonce },
    /// The client with `ticket` asking for `core`.
    Connect { core: &'a CoreId, ticket: &'a Ticket },
}

/// `HMAC-SHA256(build key, "paxon-relay program\0" | "login\0" key nonce or "connect\0" core
/// ticket | length of the name (u32 BE), name, version)`.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Seal(#[serde(with = "serde_bytes")] [u8; 32]);

impl fmt::Debug for Seal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Seal(…)")
    }
}

/// The program of a core or client, as it names itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    /// "Paxon NT"
    pub name: String,
    /// "4.0.4070"
    pub version: String,
    /// Only a release build has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seal: Option<Seal>,
}

impl Program {
    /// The program `name` in `version`, sealed for `bound` with `key` if the build has one.
    pub fn new(name: &str, version: &str, key: Option<&BuildKey>, bound: Bound<'_>) -> Program {
        let mut p = Program { name: name.into(), version: version.into(), seal: None };
        p.seal = key.map(|k| Seal(p.mac(k, bound).finalize().into_bytes().into()));
        p
    }

    /// Whether it is sealed for `bound` with `key`.
    pub fn sealed(&self, key: &BuildKey, bound: Bound<'_>) -> bool {
        self.seal.is_some_and(|s| self.mac(key, bound).verify_slice(&s.0).is_ok())
    }

    fn mac(&self, key: &BuildKey, bound: Bound<'_>) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&key.0).expect("HMAC takes any key length");
        mac.update(b"paxon-relay program\0");
        match bound {
            Bound::Login { key, nonce } => {
                mac.update(b"login\0");
                mac.update(key);
                mac.update(nonce);
            }
            Bound::Connect { core, ticket } => {
                mac.update(b"connect\0");
                mac.update(core.as_bytes());
                mac.update(ticket.as_bytes());
            }
        }
        mac.update(&(self.name.len() as u32).to_be_bytes());
        mac.update(self.name.as_bytes());
        mac.update(self.version.as_bytes());
        mac
    }
}

/// A random number of the relay that the core signs.
pub type Nonce = [u8; 32];

/// A new nonce from the system's random numbers.
pub fn nonce() -> Nonce {
    let mut n = [0; 32];
    getrandom::fill(&mut n).expect("random numbers");
    n
}

const LOGIN_CONTEXT: &[u8] = b"paxon-relay login\0";
const SESSION_CONTEXT: &[u8] = b"paxon-relay session\0";

fn login_text(nonce: &Nonce) -> Vec<u8> {
    [LOGIN_CONTEXT, nonce].concat()
}

fn session_text(session: &SessionId, nonce: &Nonce) -> Vec<u8> {
    [SESSION_CONTEXT, session.as_bytes(), nonce].concat()
}

/// The core's key pair for the relay (Ed25519), apart from its client keys.
pub struct Identity(SigningKey);

impl Identity {
    /// A new key pair from the system's random numbers.
    pub fn generate() -> Identity {
        let mut seed = [0; 32];
        getrandom::fill(&mut seed).expect("random numbers");
        Identity::from_seed(seed)
    }

    /// The key pair of a stored seed.
    pub fn from_seed(seed: [u8; 32]) -> Identity {
        Identity(SigningKey::from_bytes(&seed))
    }

    /// The seed to store.
    pub fn seed(&self) -> [u8; 32] {
        self.0.to_bytes()
    }

    /// The public key.
    pub fn public(&self) -> [u8; 32] {
        self.0.verifying_key().to_bytes()
    }

    pub fn core_id(&self) -> CoreId {
        CoreId::of(&self.public())
    }

    /// The signature of a [`ToRelay::Login`] for the challenge `nonce`.
    pub fn sign_login(&self, nonce: &Nonce) -> [u8; 64] {
        self.0.sign(&login_text(nonce)).to_bytes()
    }

    /// The signature of a [`ToRelay::Accept`] of `session` for the challenge `nonce`.
    pub fn sign_session(&self, session: &SessionId, nonce: &Nonce) -> [u8; 64] {
        self.0.sign(&session_text(session, nonce)).to_bytes()
    }

    /// The control connection's login; `program` names the core's program for it
    /// ([`Bound::Login`]).
    pub fn login(
        &self,
        nonce: &Nonce,
        tickets: Vec<TicketHash>,
        program: Option<Program>,
    ) -> ToRelay {
        ToRelay::Login {
            version: VERSION,
            key: self.public(),
            signature: self.sign_login(nonce),
            tickets,
            program,
        }
    }

    /// The data connection's answer for `session`.
    pub fn accept(&self, session: &SessionId, nonce: &Nonce) -> ToRelay {
        ToRelay::Accept {
            version: VERSION,
            key: self.public(),
            signature: self.sign_session(session, nonce),
        }
    }
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Identity({})", self.core_id())
    }
}

fn verify(key: &[u8; 32], text: &[u8], signature: &[u8; 64]) -> bool {
    let Ok(key) = VerifyingKey::from_bytes(key) else { return false };
    key.verify(text, &Signature::from_bytes(signature)).is_ok()
}

/// Whether `signature` is the login signature of `key` for `nonce`.
pub fn verify_login(key: &[u8; 32], nonce: &Nonce, signature: &[u8; 64]) -> bool {
    verify(key, &login_text(nonce), signature)
}

/// Whether `signature` is the signature of `key` for `session` and `nonce`.
pub fn verify_session(
    key: &[u8; 32],
    session: &SessionId,
    nonce: &Nonce,
    signature: &[u8; 64],
) -> bool {
    verify(key, &session_text(session, nonce), signature)
}

/// Why the relay refuses a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    /// The peer's protocol version is not served.
    Version,
    /// The core is not logged in, or did not take the session in time.
    Unreachable,
    /// The core does not know the client's ticket.
    Ticket,
    /// The core has as many sessions as it may.
    Busy,
    /// A limit of the relay: too many attempts or logins from the address, the core's data for
    /// the day, the number of tickets.
    Limit,
    /// The signature does not fit the key or the challenge.
    Signature,
    /// The session is unknown, already taken or belongs to another core.
    Session,
    /// An unexpected or unreadable message.
    Protocol,
    /// A reason of a newer relay.
    #[serde(other)]
    Unknown,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Reason::Version => "protocol version not served",
            Reason::Unreachable => "core not reachable",
            Reason::Ticket => "ticket not known",
            Reason::Busy => "core has too many sessions",
            Reason::Limit => "limit of the relay reached",
            Reason::Signature => "signature not valid",
            Reason::Session => "session not known",
            Reason::Protocol => "unexpected message",
            Reason::Unknown => "refused",
        })
    }
}

/// The messages of the core and the clients to the relay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ToRelay {
    /// Core, control connection: its key, the challenge signed and its clients' tickets.
    Login {
        version: u16,
        #[serde(with = "serde_bytes")]
        key: [u8; 32],
        #[serde(with = "serde_bytes")]
        signature: [u8; 64],
        tickets: Vec<TicketHash>,
        /// The core's program (None: not told, before 4.0.4070).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        program: Option<Program>,
    },
    /// Core, control connection: the tickets now (all of them).
    Tickets { tickets: Vec<TicketHash> },
    /// Core, data connection: takes the session of the path.
    Accept {
        version: u16,
        #[serde(with = "serde_bytes")]
        key: [u8; 32],
        #[serde(with = "serde_bytes")]
        signature: [u8; 64],
    },
    /// Client: asks for the core of the path.
    Connect {
        version: u16,
        ticket: Ticket,
        /// The client's program (None: not told, before 4.0.4070).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        program: Option<Program>,
    },
    /// Core, control connection: a notification for the app of a client that is not
    /// connected, only to a relay that names `push` in [`FromRelay::LoggedIn`]. `platform`:
    /// "android" or "ios"; `token`: the device at the push service; `payload`: the content,
    /// encrypted for the app (at most [`MAX_PUSH`] bytes).
    Notify {
        platform: String,
        token: String,
        #[serde(with = "serde_bytes")]
        payload: Vec<u8>,
    },
    /// A message of a newer peer.
    #[serde(other)]
    Unknown,
}

/// The relay's messages to the core and the clients.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum FromRelay {
    /// To the core, first on each of its connections: the relay's version and what to sign.
    Challenge {
        version: u16,
        #[serde(with = "serde_bytes")]
        nonce: Nonce,
    },
    /// To the core: the login holds. `push`: the relay passes notifications on
    /// ([`ToRelay::Notify`]; not sent when false, a relay of before sends the same bytes).
    LoggedIn {
        max_frame: u32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        push: bool,
    },
    /// To the core: the push service no longer knows the device `token` (the app is gone);
    /// the core forgets it.
    PushGone { token: String },
    /// To the core: a client waits; open a data connection for `session`.
    Incoming { session: SessionId },
    /// To both sides of a session: from now on everything passes through.
    Ready { max_frame: u32 },
    /// The connection is refused; the relay closes it.
    Refused { reason: Reason },
    /// A message of a newer relay.
    #[serde(other)]
    Unknown,
}

/// A message as bytes.
pub fn encode<T: Serialize>(message: &T) -> Vec<u8> {
    let mut out = Vec::new();
    ciborium::into_writer(message, &mut out).expect("writing to a Vec does not fail");
    out
}

/// A message from bytes; `None` if they do not read.
pub fn decode<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Option<T> {
    ciborium::from_reader(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_read_back() {
        let id = Identity::from_seed([7; 32]).core_id();
        let text = id.to_string();
        assert_eq!(text.len(), 26);
        assert_eq!(text.parse::<CoreId>(), Ok(id));
        assert_eq!(text.to_uppercase().parse::<CoreId>(), Ok(id));
        assert!("abc".parse::<CoreId>().is_err());
        let s = SessionId::random();
        assert_eq!(s.to_string().parse::<SessionId>(), Ok(s));
    }

    #[test]
    fn signatures_bind_challenge_and_session() {
        let me = Identity::from_seed([1; 32]);
        let n = [2; 32];
        let sig = me.sign_login(&n);
        assert!(verify_login(&me.public(), &n, &sig));
        assert!(!verify_login(&me.public(), &[3; 32], &sig));
        let other = Identity::from_seed([4; 32]);
        assert!(!verify_login(&other.public(), &n, &sig));
        let s = SessionId::from_bytes([5; 16]);
        let sig = me.sign_session(&s, &n);
        assert!(verify_session(&me.public(), &s, &n, &sig));
        assert!(!verify_session(&me.public(), &SessionId::from_bytes([6; 16]), &n, &sig));
        // a login signature is no session signature
        assert!(!verify_session(&me.public(), &s, &n, &me.sign_login(&n)));
    }

    #[test]
    fn tickets_differ_per_key() {
        let a = Ticket::of(&[1; 32]);
        assert_eq!(a, Ticket::of(&[1; 32]));
        assert_ne!(a, Ticket::of(&[2; 32]));
        assert_ne!(a.hash().as_bytes(), a.as_bytes());
    }

    #[test]
    fn the_push_key_is_neither_the_key_nor_the_ticket() {
        let k = push_key(&[1; 32]);
        assert_eq!(k, push_key(&[1; 32]));
        assert_ne!(k, push_key(&[2; 32]));
        assert_ne!(k, [1; 32]);
        assert_ne!(&k, Ticket::of(&[1; 32]).as_bytes());
    }

    #[test]
    fn a_seal_holds_for_its_connection_only() {
        let key = BuildKey::parse(&format!(" {}\r\n", "aB".repeat(32))).unwrap();
        for bad in ["", "ab", &"g0".repeat(32), &"ab".repeat(33)] {
            assert_eq!(BuildKey::parse(bad), None);
        }
        let other = BuildKey::parse(&"ac".repeat(32)).unwrap();
        let (core, ticket) = (Identity::from_seed([1; 32]), Ticket::of(&[2; 32]));
        let (id, public, nonce) = (core.core_id(), core.public(), [3; 32]);
        let login = Bound::Login { key: &public, nonce: &nonce };
        let connect = Bound::Connect { core: &id, ticket: &ticket };
        for (bound, not) in [(login, connect), (connect, login)] {
            let p = Program::new("Paxon NT", "4.0.4070", Some(&key), bound);
            assert!(p.sealed(&key, bound));
            assert!(!p.sealed(&other, bound));
            assert!(!p.sealed(&key, not));
            // another name with the seal of this one, also with the same letters in all
            assert!(!Program { name: "Fork".into(), ..p.clone() }.sealed(&key, bound));
            let moved = Program { name: "Paxon NT4".into(), version: ".0.4070".into(), ..p };
            assert!(!moved.sealed(&key, bound));
            assert!(!Program::new("Paxon NT", "4.0.4070", None, bound).sealed(&key, bound));
        }
        let next = Bound::Login { key: &public, nonce: &[4; 32] };
        assert!(!Program::new("Paxon NT", "4.0.4070", Some(&key), login).sealed(&key, next));
        let bound = Bound::Connect { core: &id, ticket: &Ticket::of(&[5; 32]) };
        assert!(!Program::new("Paxon NT", "4.0.4070", Some(&key), connect).sealed(&key, bound));
    }

    /// A relay of before passes the program over, and one that names none says what it said.
    #[test]
    fn a_relay_of_before_reads_a_client_that_names_its_program() {
        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        #[serde(tag = "t")]
        enum Before {
            Connect { version: u16, ticket: Ticket },
        }
        let ticket = Ticket::of(&[1; 32]);
        let id = Identity::from_seed([1; 32]).core_id();
        let bound = Bound::Connect { core: &id, ticket: &ticket };
        let program = Some(Program::new("Paxon NT", "4.0.4070", None, bound));
        let before = Before::Connect { version: 1, ticket };
        let now = encode(&ToRelay::Connect { version: 1, ticket, program });
        assert_eq!(decode::<Before>(&now).as_ref(), Some(&before));
        let silent = ToRelay::Connect { version: 1, ticket, program: None };
        assert_eq!(encode(&silent), encode(&before));
    }

    #[test]
    fn a_relay_without_push_says_what_one_of_before_said() {
        #[derive(Serialize)]
        #[serde(tag = "t")]
        enum Before {
            LoggedIn { max_frame: u32 },
        }
        let before = encode(&Before::LoggedIn { max_frame: 7 });
        assert_eq!(encode(&FromRelay::LoggedIn { max_frame: 7, push: false }), before);
        assert_eq!(decode(&before), Some(FromRelay::LoggedIn { max_frame: 7, push: false }));
    }

    #[test]
    fn unknown_messages_read() {
        #[derive(Serialize)]
        #[serde(tag = "t")]
        enum Newer {
            Later { x: u8 },
        }
        let bytes = encode(&Newer::Later { x: 1 });
        assert_eq!(decode::<ToRelay>(&bytes), Some(ToRelay::Unknown));
        assert_eq!(decode::<FromRelay>(&bytes), Some(FromRelay::Unknown));
        assert_eq!(decode::<FromRelay>(b"\xff"), None);
    }
}
