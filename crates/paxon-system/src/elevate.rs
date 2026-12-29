//! `paxon-core` run by the window to set up or remove the service (K-8): for the system
//! service with administrator rights, which the system asks the user for (Windows UAC,
//! `pkexec` on Linux, the password dialog of macOS); for the user's service as the user.

use std::path::Path;
use std::process::Command;

/// Runs `program` with `args`, with administrator rights if `elevated`; what it said, or why
/// it failed (declined rights among them).
pub fn run_core(program: &Path, args: &[&str], elevated: bool) -> Result<String, String> {
    if !elevated {
        return output(paxon_base::quiet::command(program).args(args));
    }
    run_elevated(program, args)
}

/// The output of `command`: stdout if it succeeded, else stderr (or stdout).
#[cfg_attr(windows, allow(dead_code))]
fn output(command: &mut Command) -> Result<String, String> {
    let out = command.output().map_err(|e| e.to_string())?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if out.status.success() {
        Ok(text(&out.stdout))
    } else {
        let err = text(&out.stderr);
        Err(if err.is_empty() { text(&out.stdout) } else { err })
    }
}

/// Windows: through the shell with the verb `runas` (UAC), hidden, waited for; what it said
/// comes in a file (`--report`), as its output cannot be read.
#[cfg(windows)]
fn run_elevated(program: &Path, args: &[&str]) -> Result<String, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, INFINITE, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let report =
        std::env::temp_dir().join(format!("paxon-core-{}-{stamp}.txt", std::process::id()));
    let report_arg = report.to_string_lossy().into_owned();
    let line = args
        .iter()
        .copied()
        .chain(["--report", report_arg.as_str()])
        .map(crate::service::quote_windows)
        .collect::<Vec<_>>()
        .join(" ");
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, file, params) =
        (wide("runas".as_ref()), wide(program.as_os_str()), wide(line.as_ref()));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: params.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    // SAFETY: the strings live through the call; the process handle is closed below
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        // (declined: ERROR_CANCELLED)
        return Err(std::io::Error::last_os_error().to_string());
    }
    let mut code = 1u32;
    if !info.hProcess.is_null() {
        // SAFETY: the process handle of the call above
        unsafe {
            WaitForSingleObject(info.hProcess, INFINITE);
            GetExitCodeProcess(info.hProcess, &mut code);
            CloseHandle(info.hProcess);
        }
    }
    let said = std::fs::read_to_string(&report).unwrap_or_default();
    let _ = std::fs::remove_file(&report);
    match said.split_once('\n') {
        Some(("ok", text)) => Ok(text.trim().to_string()),
        Some((_, text)) => Err(text.trim().to_string()),
        None if code == 0 => Ok(String::new()),
        None => Err(format!("paxon-core ended with {code}")),
    }
}

/// Linux: through `pkexec`, whose agent asks for the password.
#[cfg(target_os = "linux")]
fn run_elevated(program: &Path, args: &[&str]) -> Result<String, String> {
    if args.contains(&"--install-service") {
        // (pkexec leaves out the variable that tells it)
        let appimage = std::env::var_os("APPIMAGE").is_some();
        crate::service::can_run(crate::service::Scope::System, appimage)?;
    }
    output(Command::new("pkexec").arg(program).args(args))
}

/// macOS: a shell command through AppleScript `with administrator privileges`.
#[cfg(target_os = "macos")]
fn run_elevated(program: &Path, args: &[&str]) -> Result<String, String> {
    let user = output(Command::new("/usr/bin/id").arg("-un")).unwrap_or_default();
    let script = apple_script(&user, program, args);
    output(Command::new("osascript").args(["-e", &script]))
}

/// The AppleScript that runs `program` with `args` as root for `user`, who is named as `sudo`
/// does: AppleScript itself does not tell root who asked (`service::installing_user`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn apple_script(user: &str, program: &Path, args: &[&str]) -> String {
    let program = program.to_string_lossy();
    let line = std::iter::once(&*program)
        .chain(args.iter().copied())
        .map(shell_quote)
        .collect::<Vec<_>>()
        .join(" ");
    let line = format!("SUDO_USER={} {line}", shell_quote(user));
    format!(
        "do shell script \"{}\" with administrator privileges",
        line.replace('\\', "\\\\").replace('"', "\\\"")
    )
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn run_elevated(_program: &Path, _args: &[&str]) -> Result<String, String> {
    Err("no way to ask for administrator rights here".into())
}

/// `s` for a POSIX shell, in single quotes.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_for_the_shell() {
        assert_eq!(shell_quote("/Applications/Paxon.app"), "'/Applications/Paxon.app'");
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
    }

    /// Run as root, the program is told who asked, as with sudo.
    #[test]
    fn apple_script_names_the_user() {
        assert_eq!(
            apple_script("ulf", Path::new("/A b/paxon-core"), &["--config", r#"it's "x""#]),
            r#"do shell script "SUDO_USER='ulf' '/A b/paxon-core' '--config' 'it'\\''s \"x\"'" with administrator privileges"#
        );
    }

    #[test]
    fn a_program_runs_as_the_user() {
        let me = std::env::current_exe().unwrap();
        // (the test program lists its tests)
        let said =
            run_core(&me, &["--list", "--exact", "elevate::tests::texts_for_the_shell"], false);
        assert!(said.unwrap().contains("texts_for_the_shell"));
        assert!(run_core(&me, &["--no-such-option"], false).is_err());
    }
}
