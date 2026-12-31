//! The protocol between the Paxon core (`paxon-core`) and its clients (the window, later the
//! mobile app), sans-I/O apart from [`stream`], which runs it over messages ([`wire`]): binary
//! WebSocket messages ([`ws`]), directly or through a relay. Each unit below is one message.
//!
//! A connection, in this order:
//! 1. [`Prelude`]: 8 bytes in clear text, `PXNT`, protocol version, role; the client's first,
//!    then the core's with the version of the session. A core refusing the version sends its
//!    own and the program version as a message, then closes.
//! 2. The client names its key (in clear text).
//! 3. Noise `NNpsk0` with that key ([`noise`]); the prolog binds both preludes and the key name.
//! 4. [`Hello`] both ways (encrypted), the client first.
//! 5. [`ToCore`] and [`ToClient`] messages, each in pieces: one Noise message each, its plain
//!    text a flag (last piece or not) and up to [`stream::PIECE_DATA`] bytes. From
//!    [`DEFLATE_FROM`] bytes on a message is deflated where the other side's [`Hello`] says that
//!    it reads that.
//!
//! Apart from that, from the first version on and never changed: the emergency brake
//! ([`brake`]), with which a program ends its local core whatever version that speaks, and the
//! request to update the core ([`upgrade`]), which a core of any version understands.
//!
//! The messages are CBOR (serde): an enum is a map with the variant's name under `t`, a variant
//! not known is read as `Unknown`, fields not known are skipped, new fields need
//! `#[serde(default)]`. [`VERSION`] counts the changes a peer of the old version cannot read.

pub mod address;
pub mod brake;
pub mod client;
mod deflate;
mod error;
mod message;
pub mod noise;
mod prelude;
pub mod stream;
pub mod upgrade;
pub mod wire;
pub mod ws;

pub use address::{DEFAULT_PORT, with_port};
pub use deflate::DEFLATE_FROM;
pub use error::Error;
pub use message::{Hello, ToClient, ToCore, decode, encode, try_encode};
pub use noise::Key;
pub use prelude::{MAGIC, PRELUDE_LEN, Prelude, Role, session_version};

/// The protocol version: raised by a change an older peer cannot read (a field removed,
/// renamed or changed, a message removed, a required field added, framing, Noise or encoding
/// changed). Client and core connect only with the same version; the app also one ahead, and
/// one behind where the core keeps that version's messages (K-2, `paxon_core::dialect::prev`).
pub const VERSION: u16 = 2;
