//! The core's side of Paxon NT beyond `paxcore`: the extensions (transfers, remote commands,
//! passwords, station database), the building of the devices, the settings the core takes
//! from the configuration, the log; and the server that `paxon-core` runs for its clients.
//! No windows: it runs headless.

pub mod access;
pub mod archive;
pub mod aside;
pub mod backup;
pub mod cli;
pub mod clients;
pub mod core_link;
pub mod dialect;
pub mod elevate;
pub mod ext;
pub mod failed;
pub mod files;
pub mod folder;
pub mod hidden;
pub mod host;
pub mod link;
pub mod lock;
pub mod log;
pub mod network;
pub mod packages;
pub mod paths;
pub mod pgpcheck;
pub mod ports;
pub mod private;
pub mod push;
pub mod quiet;
pub mod relay;
pub mod remote;
pub mod running;
pub mod sendfile;
mod sent;
pub mod server;
pub mod service;
pub mod session;
pub mod setup;
#[cfg(feature = "shared")]
pub mod shared;
pub mod specs;
pub mod state;
pub mod station_texts;
pub mod takeover;
pub mod transfers;
pub mod transport;
pub mod upgrade;
pub mod version;
