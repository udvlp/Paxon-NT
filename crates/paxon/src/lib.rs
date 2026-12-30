//! The program `paxon` ([`window`], with the running program in `app`), and the parts that work
//! without windows: the devices as ports of the core, the settings for the core, the forms and
//! their resources, the AXUDP self test; also what the developer tool `paxon-dev` needs
//! (`form_set`). In a library so that the shared library of the Windows and macOS packages
//! (crate `paxon-shared`) holds it.

mod app;
#[cfg(not(target_family = "wasm"))]
mod args;
#[cfg(target_family = "wasm")]
pub mod web;
#[cfg(not(target_family = "wasm"))]
pub mod window;
/// The pictures of the handbook, the program in given states (feature `scenes`).
#[cfg(any(test, feature = "scenes"))]
pub use app::scenes;
// `crate::Forms` and `crate::action_of` for the modules of `app`
use form_set::{Forms, action_of};

pub mod controls;
#[cfg(not(target_family = "wasm"))]
pub mod crash;
#[cfg(target_os = "linux")]
pub mod desktop;
pub mod device_page;
pub mod dialogs;
pub mod follow;
pub mod form_set;
pub mod forms;
pub mod handbook;
#[cfg(not(target_family = "wasm"))]
pub mod instance;
pub mod node_form;
pub mod os;
pub mod pcapng;
pub mod picture;
#[cfg(target_os = "macos")]
mod quit;
pub mod resources;
#[cfg(not(target_family = "wasm"))]
pub mod selftest;
pub mod settings_form;
pub mod sound_scheme;
pub mod status_text;

// The core's side lives in crates of its own; its modules keep their paths here.
pub use paxon_base::{log, version};
pub use paxon_engine::{
    core_link, ext, host, pgpcheck, port_words, ports, remote, sendfile, setup, specs, state,
    station_texts, transfers,
};
pub use paxon_link::{folder, link, packages};
#[cfg(not(target_family = "wasm"))]
pub use paxon_system::session;
