//! `paxon-flexnet`: the 32-bit helper process through which a 64-bit Paxon uses PC/FlexNet.
//!
//! `flxapi32.dll` is a 32-bit DLL; this program is built for i686
//! (`cargo build -p flexnet-helper --target i686-pc-windows-msvc --release`), loads the DLL and
//! serves Paxon's kernel calls on stdin/stdout (protocol: `flexnet_api::proto`). Paxon starts it
//! (it lies next to `paxon.exe`) and ends it by closing stdin.
//!
//! `paxon-flexnet --fake` serves an in-memory kernel instead (`flexnet_api::fake`): the tests
//! use it on every system, without FlexNet.

// no console window when Paxon starts it
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io;

use flexnet_api::KernelError;
use flexnet_api::fake::FakeKernel;
use flexnet_api::serve::serve;

fn main() {
    let fake = std::env::args().skip(1).any(|a| a == "--fake");
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    // a broken pipe only means that Paxon has gone
    let _ = if fake {
        serve(|| Ok(FakeKernel::default()), &mut input, &mut output)
    } else {
        serve(open_kernel, &mut input, &mut output)
    };
}

#[cfg(windows)]
fn open_kernel() -> Result<flexnet_api::dll::Dll, KernelError> {
    flexnet_api::dll::Dll::load()?.init()
}

#[cfg(not(windows))]
fn open_kernel() -> Result<FakeKernel, KernelError> {
    Err(KernelError::Unavailable)
}
