//! The starters of the Windows and macOS packages. There `paxon` and `paxon-core` are small
//! programs that run the window or the core from the shared library beside them (crate
//! `paxon-shared`: `paxon_nt.dll`, `libpaxon_nt.dylib` in the app's `Contents/Frameworks`),
//! which holds the code they share once instead of in each program. The library runs in the
//! starter's process: the program's path, its command line, the service and the firewall rule
//! stay those of `paxon` and `paxon-core`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The library's entry of the window.
pub const WINDOW: &str = "paxon_run_window";
/// The library's entry of the core.
pub const CORE: &str = "paxon_run_core";

/// The library, relative to the folder of the program.
pub const LIBRARY: &str = if cfg!(windows) {
    "paxon_nt.dll"
} else if cfg!(target_os = "macos") {
    "../Frameworks/libpaxon_nt.dylib"
} else {
    "libpaxon_nt.so"
};

/// Runs the library's entry `entry` ([`WINDOW`], [`CORE`]); its exit code.
pub fn start(entry: &str) -> ExitCode {
    match call(entry) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            tell(&e);
            ExitCode::FAILURE
        }
    }
}

/// The library beside the program `exe`.
pub fn library(exe: &Path) -> PathBuf {
    exe.parent().unwrap_or(Path::new(".")).join(LIBRARY)
}

fn call(entry: &str) -> Result<u8, String> {
    let exe = std::env::current_exe().map_err(|e| format!("the program's path: {e}"))?;
    let path = library(&exe);
    // SAFETY: the library is Paxon's own, installed beside this program; its entries take
    // nothing and return the exit code. It stays loaded: threads of the program may run on
    // until the process ends.
    unsafe {
        let lib =
            libloading::Library::new(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let run = lib
            .get::<unsafe extern "C" fn() -> u8>(entry.as_bytes())
            .map_err(|e| format!("{}: {entry}: {e}", path.display()))?;
        let code = run();
        std::mem::forget(lib);
        Ok(code)
    }
}

/// Why the program cannot start: on the error output, and on Windows in a message box too
/// (the window's program has no console).
fn tell(why: &str) {
    crate::log::to_stderr(format_args!("Paxon NT cannot start: {why}"));
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let text = wide(&format!("Paxon NT cannot start:\n{why}"));
        let title = wide("Paxon NT");
        // SAFETY: both strings end with a NUL and live through the call.
        unsafe {
            MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_is_beside_the_program() {
        let exe = Path::new("dir").join("paxon-core");
        assert_eq!(library(&exe), Path::new("dir").join(LIBRARY));
    }
}
