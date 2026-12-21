//! The core's side of Paxon NT beyond `paxcore`: the extensions (transfers, remote commands,
//! passwords, station database), the building of the devices, the settings the core takes
//! from the configuration, the log; and the server that `paxon-core` runs for its clients.
//! No windows: it runs headless.

// 32-bit ARM is built with 64-bit time_t (`.cargo/config.toml`): the libasound of Debian 13
// armhf and later expects it (libasound2t64). Built without that setting, it stops here.
#[cfg(all(target_os = "linux", target_arch = "arm"))]
const _: () = assert!(
    std::mem::size_of::<libc::time_t>() == 8,
    "armhf needs 64-bit time_t: --cfg=libc_unstable_gnu_time_bits=\"64\" (.cargo/config.toml)"
);

pub mod access;
pub mod cli;
pub mod clients;
pub mod core_link;
pub mod dialect;
pub mod elevate;
pub mod ext;
pub mod failed;
pub mod files;
pub mod folder;
pub mod host;
pub mod link;
pub mod lock;
pub mod log;
pub mod network;
pub mod pgpcheck;
pub mod ports;
pub mod relay;
pub mod remote;
pub mod sendfile;
pub mod server;
pub mod service;
pub mod session;
pub mod setup;
#[cfg(feature = "shared")]
pub mod shared;
pub mod station_texts;
pub mod takeover;
pub mod transfers;
pub mod transport;
pub mod upgrade;
pub mod version;
