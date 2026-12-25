//! `paxon`: the window ([`paxon::window`]). With the feature `shared` (the Windows and macOS
//! packages) a small starter of the shared library that holds the window and the core once
//! ([`paxon_base::shared`]).

// a GUI program without a console window of its own (instance::attach_console)
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(feature = "shared"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    paxon::window::main()
}

#[cfg(feature = "shared")]
fn main() -> std::process::ExitCode {
    paxon_base::shared::start(paxon_base::shared::WINDOW)
}
