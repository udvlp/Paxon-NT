//! The shared library of the Windows and macOS packages (`paxon_nt.dll`, `libpaxon_nt.dylib`):
//! the window and the core once, run by the small starters `paxon` and `paxon-core` (their
//! feature `shared`, `paxon_base::shared`) in their own process. The two programs would
//! otherwise each carry the standard library, the settings, the protocol, TLS and much more.

use std::panic::{AssertUnwindSafe, catch_unwind};

/// A panic that reached the entry: the exit code Rust gives a program that panics.
const PANICKED: u8 = 101;

/// The window, `paxon`; the exit code.
#[unsafe(no_mangle)]
pub extern "C" fn paxon_run_window() -> u8 {
    let run = || match paxon::window::main() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Error: {e:?}");
            1
        }
    };
    catch_unwind(AssertUnwindSafe(run)).unwrap_or(PANICKED)
}

/// The core, `paxon-core`; the exit code.
#[unsafe(no_mangle)]
pub extern "C" fn paxon_run_core() -> u8 {
    catch_unwind(paxon_core::cli::exit_code).unwrap_or(PANICKED)
}
