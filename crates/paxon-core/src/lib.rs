//! The core's side of Paxon NT beyond `paxcore`: the extensions (transfers, remote commands,
//! passwords, station database), the building of the devices, the settings the core takes
//! from the configuration, the log; and the server that `paxon-core` runs for its clients.
//! No windows: it runs headless.

pub mod archive;
pub mod backup;
pub mod cli;
pub mod dialect;
pub mod files;
pub mod hidden;
pub mod network;
pub mod push;
pub mod relay;
pub mod server;
