//! The parts of the program that work without windows: the devices as ports of the core,
//! the settings for the core, the forms and their resources, the AXUDP self test; also what
//! the developer tool `paxon-dev` needs (`form_set`).

pub mod controls;
pub mod crash;
#[cfg(target_os = "linux")]
pub mod desktop;
pub mod device_page;
pub mod dialogs;
pub mod form_set;
pub mod forms;
pub mod instance;
pub mod os;
pub mod print;
pub mod resources;
pub mod selftest;
pub mod settings_form;
pub mod sound_scheme;

// The core's side lives in paxon-core; its modules keep their paths here.
pub use paxon_core::{
    core_link, ext, folder, host, link, log, pgpcheck, ports, remote, sendfile, session, setup,
    station_texts, transfers, version,
};
