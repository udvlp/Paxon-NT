//! The Paxon relay (`paxon-relay`): a core behind NAT and its clients both connect outward to
//! the relay, which pairs them by core ID and ticket and passes their bytes through. Prelude,
//! Noise and messages run end to end between client and core; the relay sees only ciphertext
//! and never reads it. Whoever knows a core's ID learns from the answer to a session
//! request (`Ticket` or `Unreachable`) whether that core is online: accepted (CC-38).
//!
//! [`protocol`] is the relay's own protocol (for the relay, the core and the clients); the
//! server ([`server`], feature `server`) runs on tokio and keeps nothing on disk.

pub mod access;
pub mod protocol;

#[cfg(feature = "server")]
pub mod server;
