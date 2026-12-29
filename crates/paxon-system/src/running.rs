//! The programs that run from a folder out of the way of the Windows setup, and started again
//! afterwards. The setup replaces the programs and can do so only once none of them runs.
//! [`close`] (`paxon-core --close-running DIR --again FOLDER`) ends the windows, then the
//! cores that go on without one, as the end of the session would ([`crate::session`]:
//! settings, consoles and links are kept), and notes in FOLDER how they ran: `core.txt` and
//! `window.txt`, a line each. [`start_again`] (`--start-again FILE`) starts what a note names
//! as the user of the desktop, for the setup runs as administrator.
//!
//! Every version answers to it: the hidden window of `session` is found by its class. The
//! programs of other users' sessions and the system service have theirs on another desktop;
//! the setup stops the service itself.

// (the notes are written and read on Windows only)
#![cfg_attr(not(windows), allow(dead_code))]

use std::path::{Path, PathBuf};

/// The cores to be started again.
pub const CORES: &str = "core.txt";
/// The windows to be started again.
pub const WINDOWS: &str = "window.txt";

/// The core's options for coming back (`aside::come_back`).
pub const COME_BACK: &str = "--come-back";

/// A program that ran, as it is started again.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Again {
    program: PathBuf,
    /// `--config` with the settings, if it had one.
    config: Option<PathBuf>,
    /// `--lang` of a window.
    lang: Option<String>,
    /// `--listen` of a core.
    listen: Option<String>,
    /// The core of the user's service (a task of the task scheduler).
    task: bool,
}

impl Again {
    /// From the arguments of the running program (without its name). None: its settings have a
    /// path that only its own folder tells.
    fn of(program: &Path, args: &[String]) -> Option<Again> {
        let value =
            |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
        let config = value("--config").map(PathBuf::from);
        if config.as_ref().is_some_and(|c| !c.is_absolute()) {
            return None;
        }
        Some(Again {
            program: program.to_path_buf(),
            config,
            lang: value("--lang"),
            listen: value("--listen"),
            task: args.iter().any(|a| a == "--service"),
        })
    }

    fn is_core(&self) -> bool {
        is_core(&self.program)
    }

    fn to_line(&self) -> String {
        let mut fields = vec![self.program.display().to_string()];
        if let Some(c) = &self.config {
            fields.push(format!("config={}", c.display()));
        }
        if let Some(l) = &self.lang {
            fields.push(format!("lang={l}"));
        }
        if let Some(l) = &self.listen {
            fields.push(format!("listen={l}"));
        }
        if self.task {
            fields.push("task".into());
        }
        fields.join("\t")
    }

    fn parse(line: &str) -> Option<Again> {
        let mut fields = line.split('\t');
        let program = PathBuf::from(fields.next().filter(|p| !p.is_empty())?);
        let mut a = Again { program, config: None, lang: None, listen: None, task: false };
        for f in fields {
            match f.split_once('=') {
                Some(("config", v)) => a.config = Some(v.into()),
                Some(("lang", v)) => a.lang = Some(v.into()),
                Some(("listen", v)) => a.listen = Some(v.into()),
                None if f == "task" => a.task = true,
                _ => return None,
            }
        }
        Some(a)
    }

    /// The arguments that name the settings, the language and the address.
    fn args(&self) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(c) = &self.config {
            args.extend(["--config".to_string(), c.display().to_string()]);
        }
        if let Some(l) = self.lang.as_ref().filter(|_| !self.is_core()) {
            args.extend(["--lang".to_string(), l.clone()]);
        }
        if let Some(l) = self.listen.as_ref().filter(|_| self.is_core()) {
            args.extend(["--listen".to_string(), l.clone()]);
        }
        args
    }
}

/// Whether `program` is the core, not the window.
fn is_core(program: &Path) -> bool {
    program.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("paxon-core"))
}

/// Adds the lines of `ran` that are not there yet to the note `name` in `folder`.
fn note(folder: &Path, name: &str, ran: &[Again]) -> Result<(), String> {
    if ran.is_empty() {
        return Ok(());
    }
    let path = folder.join(name);
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    for a in ran {
        let line = a.to_line();
        if !text.lines().any(|l| l == line) {
            text.push_str(&line);
            text.push('\n');
        }
    }
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Ends the programs running from the folder `dir`; how they ran goes to `again`, if given.
/// Err: some do not end.
pub fn close(dir: &Path, again: Option<&Path>) -> Result<(), String> {
    #[cfg(windows)]
    return windows::close(dir, again);
    #[cfg(not(windows))]
    {
        let _ = (dir, again);
        Err("only for the Windows setup".into())
    }
}

/// Starts the programs of the note `file` again.
pub fn start_again(file: &Path) -> Result<(), String> {
    #[cfg(windows)]
    return windows::start_again(file);
    #[cfg(not(windows))]
    {
        let _ = file;
        Err("only for the Windows setup".into())
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use windows_sys::Wdk::System::Threading::{
        NtQueryInformationProcess, ProcessCommandLineInformation,
    };
    use windows_sys::Win32::Foundation::{
        CloseHandle, HANDLE, LocalFree, UNICODE_STRING, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
    use windows_sys::Win32::System::Environment::{
        CreateEnvironmentBlock, DestroyEnvironmentBlock,
    };
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::Shell::CommandLineToArgvW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ENDSESSION_CLOSEAPP, FindWindowExW, GetShellWindow, GetWindowThreadProcessId,
        SendNotifyMessageW, WM_ENDSESSION,
    };

    use super::{Again, COME_BACK, CORES, WINDOWS, is_core, note};

    /// How long a program may take to end (`session` waits as long).
    const END: Duration = Duration::from_secs(35);
    /// How long the core of a window just closed may take to end by itself (it waits 3 seconds
    /// for a window started again, `server::Alone`): longer, and it goes on without one.
    const ALONE: Duration = Duration::from_secs(5);
    /// How long a core may take to come back.
    const COME: Duration = Duration::from_secs(30);

    /// A handle closed when dropped.
    struct Handle(HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: a handle of this module's own, closed once
            unsafe { CloseHandle(self.0) };
        }
    }

    impl Handle {
        /// Whether the process ends within `limit`.
        fn ends(&self, limit: Duration) -> bool {
            let ms = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX - 1);
            // SAFETY: a live process handle opened to be waited for
            unsafe { WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 }
        }
    }

    fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain([0]).collect()
    }

    /// A program running from the folder.
    struct Program {
        window: isize,
        pid: u32,
        process: Handle,
        path: PathBuf,
    }

    impl Program {
        fn is_core(&self) -> bool {
            is_core(&self.path)
        }

        /// How it is started again. Its command line not known (Windows 7), as without
        /// arguments.
        fn again(&self) -> Option<Again> {
            Again::of(&self.path, &arguments(&self.process).unwrap_or_default())
        }

        /// Asks it to end as the end of the session does.
        fn ask(&self) {
            // SAFETY: a message without pointers, to a window of another process, not waited for
            unsafe {
                SendNotifyMessageW(self.window as _, WM_ENDSESSION, 1, ENDSESSION_CLOSEAPP as isize)
            };
        }
    }

    /// The path of the program of a process.
    fn path_of(process: &Handle) -> Option<PathBuf> {
        let mut buffer = vec![0u16; 32768];
        let mut len = buffer.len() as u32;
        // SAFETY: a live handle and a buffer of `len` characters
        let ok = unsafe {
            QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut len)
        };
        (ok != 0).then(|| OsString::from_wide(&buffer[..len as usize]).into())
    }

    /// The arguments of a process, without the program's name.
    fn arguments(process: &Handle) -> Option<Vec<String>> {
        // (a UNICODE_STRING, aligned as one, with its text behind it)
        let mut buffer = vec![0u64; 16 * 1024];
        let size = u32::try_from(buffer.len() * 8).ok()?;
        let mut used = 0;
        // SAFETY: a live handle and a buffer of `size` bytes
        let status = unsafe {
            NtQueryInformationProcess(
                process.0,
                ProcessCommandLineInformation,
                buffer.as_mut_ptr().cast(),
                size,
                &mut used,
            )
        };
        if status < 0 {
            return None;
        }
        // SAFETY: filled by the call above: the string points into the buffer, which lives on
        let line = unsafe {
            let s = &*buffer.as_ptr().cast::<UNICODE_STRING>();
            if s.Buffer.is_null() {
                return None;
            }
            std::slice::from_raw_parts(s.Buffer, usize::from(s.Length) / 2)
        };
        split(line)
    }

    /// The arguments of a command line, without the program's name.
    fn split(line: &[u16]) -> Option<Vec<String>> {
        let line: Vec<u16> = line.iter().copied().chain([0]).collect();
        let mut count = 0;
        // SAFETY: a NUL-terminated string; the list it returns has `count` such strings and is
        // freed once
        unsafe {
            let list = CommandLineToArgvW(line.as_ptr(), &mut count);
            if list.is_null() {
                return None;
            }
            let args = (1..usize::try_from(count).unwrap_or(0))
                .map(|i| {
                    let p = *list.add(i);
                    let len = (0..).take_while(|&n| *p.add(n) != 0).count();
                    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
                })
                .collect();
            LocalFree(list as *mut c_void);
            Some(args)
        }
    }

    /// The programs running from the folder `dir` on this desktop.
    fn programs(dir: &Path) -> Vec<Program> {
        let class = wide(crate::session::CLASS);
        let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        let mut found = Vec::new();
        let mut window = std::ptr::null_mut();
        loop {
            // SAFETY: NUL-terminated class name; the window before is null or was returned by
            // this call (gone since, the call fails and the search ends)
            window = unsafe {
                FindWindowExW(std::ptr::null_mut(), window, class.as_ptr(), std::ptr::null())
            };
            if window.is_null() {
                return found;
            }
            let mut pid = 0;
            // SAFETY: a window handle, which may be gone (then the process is 0)
            unsafe { GetWindowThreadProcessId(window, &mut pid) };
            let access = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
            // SAFETY: opens a process by its number; the handle is checked
            let process = unsafe { OpenProcess(access, 0, pid) };
            if pid == 0 || pid == std::process::id() || process.is_null() {
                continue;
            }
            let process = Handle(process);
            let Some(path) = path_of(&process) else { continue };
            let own = path.canonicalize().unwrap_or_else(|_| path.clone());
            if own.parent() == Some(dir.as_path()) {
                found.push(Program { window: window as isize, pid, process, path });
            }
        }
    }

    /// Asks `programs` to end and waits for it; those that do not are named.
    fn end(programs: &[Program]) -> Result<(), String> {
        for p in programs {
            p.ask();
        }
        let begun = Instant::now();
        let left: Vec<String> = programs
            .iter()
            .filter(|p| !p.process.ends(END.saturating_sub(begun.elapsed())))
            .map(|p| format!("{} (process {})", p.path.display(), p.pid))
            .collect();
        if left.is_empty() { Ok(()) } else { Err(format!("still running: {}", left.join(", "))) }
    }

    pub fn close(dir: &Path, again: Option<&Path>) -> Result<(), String> {
        let noted = |name: &str, programs: &[Program]| {
            let Some(folder) = again else { return Ok(()) };
            let ran: Vec<Again> = programs.iter().filter_map(Program::again).collect();
            note(folder, name, &ran)
        };
        let windows: Vec<Program> = programs(dir).into_iter().filter(|p| !p.is_core()).collect();
        noted(WINDOWS, &windows)?;
        end(&windows)?;
        // the core of a window ends with it, unless it is to go on without one
        let mut cores = programs(dir);
        if !windows.is_empty() {
            let begun = Instant::now();
            cores.retain(|c| !c.process.ends(ALONE.saturating_sub(begun.elapsed())));
        }
        noted(CORES, &cores)?;
        end(&cores)
    }

    pub fn start_again(file: &Path) -> Result<(), String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut failed = Vec::new();
        for again in text.lines().filter_map(Again::parse) {
            if let Err(e) = start(&again) {
                failed.push(format!("{}: {e}", again.program.display()));
            }
        }
        if failed.is_empty() { Ok(()) } else { Err(failed.join("\n")) }
    }

    fn start(again: &Again) -> Result<(), String> {
        let args = again.args();
        if !again.is_core() {
            return run_as_user(&again.program, &args).map(|_| ());
        }
        if again.task {
            return crate::service::windows::run_task();
        }
        if again.listen.is_some() {
            // (started by hand: it goes on without a window by itself, and the core that
            // `--come-back` starts listens where the settings say)
            return run_as_user(&again.program, &args).map(|_| ());
        }
        let back: Vec<String> = [COME_BACK.to_string()].into_iter().chain(args.clone()).collect();
        let process = run_as_user(&again.program, &back)?;
        if process.ends(COME) && process_code(&process) == Some(0) {
            return Ok(());
        }
        // (the version before, an installation that failed, does not know the option: it goes on
        // if its settings say so)
        let alone: Vec<String> = ["--with-clients".to_string()].into_iter().chain(args).collect();
        run_as_user(&again.program, &alone).map(|_| ())
    }

    fn process_code(process: &Handle) -> Option<u32> {
        let mut code = 0;
        // SAFETY: a live process handle
        (unsafe { GetExitCodeProcess(process.0, &mut code) } != 0).then_some(code)
    }

    /// Starts `program` with the rights and the environment of the user of the desktop: as a
    /// child of the Explorer, whose token it gets.
    fn run_as_user(program: &Path, args: &[String]) -> Result<Handle, String> {
        let failed = |what: &str| format!("{what}: {}", std::io::Error::last_os_error());
        let mut line: Vec<u16> = {
            let program = crate::service::quote_windows(&program.display().to_string());
            let args = args.iter().map(|a| crate::service::quote_windows(a));
            wide([program].into_iter().chain(args).collect::<Vec<_>>().join(" "))
        };
        let folder = program.parent().map(wide);
        // SAFETY: every handle is checked and closed by its owner; the attribute list lives in
        // `list`, the parent's handle and the strings live until the process is made
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(GetShellWindow(), &mut pid);
            let shell =
                OpenProcess(PROCESS_CREATE_PROCESS | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if pid == 0 || shell.is_null() {
                return Err(failed("the user's desktop"));
            }
            let shell = Handle(shell);
            let mut token = std::ptr::null_mut();
            if OpenProcessToken(shell.0, TOKEN_QUERY | TOKEN_DUPLICATE, &mut token) == 0 {
                return Err(failed("the user's token"));
            }
            let token = Handle(token);
            let mut environment = std::ptr::null_mut();
            if CreateEnvironmentBlock(&mut environment, token.0, 0) == 0 {
                return Err(failed("the user's environment"));
            }
            let mut size = 0;
            InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut size);
            let mut list = vec![0usize; size.div_ceil(size_of::<usize>())];
            let attributes: LPPROC_THREAD_ATTRIBUTE_LIST = list.as_mut_ptr().cast();
            let mut made = Err(failed("the start as the user"));
            if InitializeProcThreadAttributeList(attributes, 1, 0, &mut size) != 0 {
                let set = UpdateProcThreadAttribute(
                    attributes,
                    0,
                    PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                    (&raw const shell.0).cast(),
                    size_of::<HANDLE>(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                );
                let mut info = STARTUPINFOEXW::default();
                info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
                info.lpAttributeList = attributes;
                let mut process = PROCESS_INFORMATION::default();
                let ok = set != 0
                    && CreateProcessW(
                        std::ptr::null(),
                        line.as_mut_ptr(),
                        std::ptr::null(),
                        std::ptr::null(),
                        0,
                        EXTENDED_STARTUPINFO_PRESENT
                            | CREATE_UNICODE_ENVIRONMENT
                            | CREATE_NO_WINDOW,
                        environment,
                        folder.as_ref().map_or(std::ptr::null(), |f| f.as_ptr()),
                        &info.StartupInfo,
                        &mut process,
                    ) != 0;
                made = if ok {
                    CloseHandle(process.hThread);
                    Ok(Handle(process.hProcess))
                } else {
                    Err(failed("the start as the user"))
                };
                DeleteProcThreadAttributeList(attributes);
            }
            DestroyEnvironmentBlock(environment);
            made
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_command_line_is_split() {
            let line: Vec<u16> =
                r#""C:\Program Files\Paxon\paxon.exe" --config "D:\my data\x.toml" --lang EN"#
                    .encode_utf16()
                    .collect();
            assert_eq!(split(&line).unwrap(), ["--config", r"D:\my data\x.toml", "--lang", "EN"]);
        }

        /// The arguments of a running process are read (this one).
        #[test]
        fn the_arguments_of_a_process() {
            // SAFETY: opens this process; closed by its owner
            let me = Handle(unsafe {
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, std::process::id())
            });
            let mine: Vec<String> = std::env::args().skip(1).collect();
            assert_eq!(arguments(&me), Some(mine));
            assert_eq!(path_of(&me), std::env::current_exe().ok());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn again(program: &str, args: &[&str]) -> Option<Again> {
        Again::of(Path::new(program), &args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn a_program_is_noted_as_it_ran() {
        let settings = std::env::temp_dir().join("my data").join("x.toml").display().to_string();
        let window = again("paxon.exe", &["--config", &settings, "--lang", "EN"]).unwrap();
        assert_eq!(window.args(), ["--config", &settings, "--lang", "EN"]);
        let core = again("paxon-core.exe", &["--config", &settings, "--with-clients"]).unwrap();
        assert!(core.is_core() && !core.task && !window.is_core());
        assert_eq!(core.args(), ["--config", &settings]);
        // one started by hand for windows on other computers listens there again
        let listens = again("paxon-core.exe", &["--listen", "0.0.0.0:7040"]).unwrap();
        assert_eq!(listens.args(), ["--listen", "0.0.0.0:7040"]);
        assert_eq!(Again::parse(&listens.to_line()), Some(listens));
        let task = again("paxon-core.exe", &["--service"]).unwrap();
        assert!(task.task && task.args().is_empty());
        for a in [&window, &core, &task] {
            assert_eq!(Again::parse(&a.to_line()).as_ref(), Some(a));
        }
        // an import of the first start is not made again
        let import = again("paxon.exe", &["--import-registry"]).unwrap();
        assert!(import.args().is_empty());
        // a path that only the folder it was started in tells
        assert_eq!(again("paxon.exe", &["--config", "x.toml"]), None);
        assert_eq!(Again::parse(""), None);
        assert_eq!(Again::parse("paxon.exe\twhat"), None);
    }

    /// Asked twice (the setup tries again), a note names each program once and forgets none.
    #[test]
    fn notes_are_added_to() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (again("paxon.exe", &[]).unwrap(), again("paxon.exe", &["--lang", "EN"]));
        note(dir.path(), WINDOWS, &[]).unwrap();
        assert!(!dir.path().join(WINDOWS).exists());
        note(dir.path(), WINDOWS, std::slice::from_ref(&a)).unwrap();
        note(dir.path(), WINDOWS, &[a, b.unwrap()]).unwrap();
        let text = std::fs::read_to_string(dir.path().join(WINDOWS)).unwrap();
        assert_eq!(text, "paxon.exe\npaxon.exe\tlang=EN\n");
    }
}
