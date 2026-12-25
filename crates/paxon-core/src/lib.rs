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
pub mod dialect;
pub mod elevate;
pub mod failed;
pub mod files;
pub mod folder;
pub mod hidden;
pub mod link;
pub mod lock;
pub mod network;
pub mod packages;
pub mod push;
pub mod relay;
pub mod running;
pub mod server;
pub mod service;
pub mod session;
pub mod takeover;
pub mod transport;
pub mod upgrade;
