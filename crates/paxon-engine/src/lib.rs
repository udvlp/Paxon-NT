//! The core in a process, from the settings to the running [`paxcore::CoreLink`] ([`host`],
//! [`core_link`]): the extensions of `paxcore` ([`ext`]: transfers, remote commands, passwords,
//! PGP, the station database), what they share ([`state`]), the devices ([`specs`], [`ports`]) and
//! the core's settings ([`setup`], looked over by [`check`]; the words of the check of a port: [`port_words`]). No windows, no network of its own: the server for clients is
//! `paxon-core`.

pub mod beacons;
pub mod check;
pub mod core_link;
pub mod ext;
pub mod host;
mod mail;
pub mod pgpcheck;
pub mod port_words;
pub mod ports;
pub mod remote;
pub mod sendfile;
mod sent;
pub mod setup;
pub mod specs;
pub mod state;
pub mod station_texts;
pub mod transfers;
