//! Programs run by Paxon without a console window.

use std::ffi::OsStr;
use std::process::Command;

/// `program` to be run without a console window on Windows. The window has no console: for a
/// console program it starts (`schtasks`, `paxon-core`) the system would make one, and with
/// Windows Terminal as the default terminal start that, unseen, before the program runs. The
/// window waited for it whenever Reachable from other computers opened: some 400 instead of
/// 30 ms with the terminal running already.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}
