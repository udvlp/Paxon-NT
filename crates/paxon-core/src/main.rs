//! `paxon-core`: the Paxon core as a program of its own ([`paxon_core::cli`]). With the feature
//! `shared` (the Windows and macOS packages) a small starter of the shared library that holds
//! the window and the core once ([`paxon_core::shared`]).

#[cfg(not(feature = "shared"))]
fn main() -> std::process::ExitCode {
    paxon_core::cli::main()
}

#[cfg(feature = "shared")]
fn main() -> std::process::ExitCode {
    paxon_core::shared::start(paxon_core::shared::CORE)
}
