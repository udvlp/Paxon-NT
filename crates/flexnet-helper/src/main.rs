//! `paxon-flexnet`: the 32-bit helper process through which a 64-bit Paxon uses PC/FlexNet.
//!
//! `flxapi32.dll` is a 32-bit DLL; this program is built for i686
//! (`cargo build -p flexnet-helper --target i686-pc-windows-msvc --release`), loads the DLL and
//! serves Paxon's kernel calls on stdin/stdout (protocol: `flexnet_api::proto`). Paxon starts it
//! (it lies next to `paxon.exe`) and ends it by closing stdin.
//!
//! `paxon-flexnet --fake` serves an in-memory kernel instead (`flexnet_api::fake`): the tests
//! use it on every system, without FlexNet.
//!
//! `paxon-flexnet --pipe <name>` (Windows) serves on the named pipes `<name>-requests` and
//! `<name>-responses` instead of stdin/stdout: Paxon starts it so, with administrator rights,
//! when the DLL needs them (it creates its shared memory in the `Global\` namespace); such a
//! process gets no pipes for stdin/stdout from Paxon.

// no console window when Paxon starts it
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io::{self, Read, Write};

use flexnet_api::KernelError;
use flexnet_api::fake::FakeKernel;
use flexnet_api::serve::serve;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let fake = args.iter().any(|a| a == "--fake");
    let pipe = args.iter().position(|a| a == "--pipe").and_then(|i| args.get(i + 1));
    let (mut input, mut output): (Box<dyn Read>, Box<dyn Write>) = match pipe {
        Some(name) => match open_pipes(name) {
            Ok(pipes) => pipes,
            // nobody to tell: Paxon sees the helper end
            Err(_) => std::process::exit(2),
        },
        None => (Box::new(io::stdin().lock()), Box::new(io::stdout().lock())),
    };
    // a broken pipe only means that Paxon has gone
    let _ = if fake {
        serve(|| Ok(FakeKernel::default()), &mut input, &mut output)
    } else {
        serve(open_kernel, &mut input, &mut output)
    };
}

/// The named pipes of `--pipe`: requests to read, responses to write (one pipe for each way,
/// so that Paxon can wait for an answer while it writes).
fn open_pipes(name: &str) -> io::Result<(Box<dyn Read>, Box<dyn Write>)> {
    if !name.starts_with(r"\\.\pipe\paxon-flexnet-") {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let requests = std::fs::File::open(format!("{name}-requests"))?;
    let responses = std::fs::OpenOptions::new().write(true).open(format!("{name}-responses"))?;
    Ok((Box::new(io::BufReader::new(requests)), Box::new(responses)))
}

#[cfg(windows)]
fn open_kernel() -> Result<flexnet_api::dll::Dll, KernelError> {
    flexnet_api::dll::Dll::load()?.init()
}

#[cfg(not(windows))]
fn open_kernel() -> Result<FakeKernel, KernelError> {
    Err(KernelError::Unavailable)
}
