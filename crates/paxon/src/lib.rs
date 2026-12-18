//! The parts of the program that work without windows: the devices as ports of the core,
//! the settings for the core, the forms and their resources, the AXUDP self test; also what
//! the developer tool `paxon-dev` needs (`form_set`).

pub mod controls;
pub mod core_link;
pub mod crash;
#[cfg(target_os = "linux")]
pub mod desktop;
pub mod device_page;
pub mod dialogs;
pub mod ext;
pub mod form_set;
pub mod forms;
pub mod instance;
pub mod log;
pub mod os;
pub mod pgpcheck;
pub mod ports;
pub mod print;
pub mod remote;
pub mod resources;
pub mod selftest;
pub mod sendfile;
pub mod session;
pub mod settings_form;
pub mod setup;
pub mod sound_scheme;
pub mod station_texts;
pub mod transfers;
pub mod version;
