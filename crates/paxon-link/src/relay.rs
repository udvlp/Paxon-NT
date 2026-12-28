//! The way through a relay (`paxon-relay`): a client's ([`client`]) and the key pair the core is
//! known by there ([`key`]), waiting for a socket ([`wait`]). The core's own link to it is in `paxon-core`.

pub mod client;
pub mod key;
pub mod wait;
