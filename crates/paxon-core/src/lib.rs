//! The core as a program of its own, `paxon-core` ([`cli`]): the server its clients connect to
//! ([`server`]), the listener for other computers ([`network`]), the link to a relay ([`relay`]),
//! the notifications for the app ([`push`]) and the files of clients on other computers
//! ([`files`]), the ports of other Paxons ([`borrow`]). The core itself is `paxon-engine`; the window shares the crates below this one,
//! never this one.

pub mod borrow;
pub mod cli;
pub mod dialect;
pub mod files;
pub mod hidden;
pub mod network;
pub mod push;
pub mod relay;
pub mod server;
