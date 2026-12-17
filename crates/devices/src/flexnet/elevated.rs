//! The helper `paxon-flexnet` started with administrator rights (Windows): `flxapi32.dll`
//! creates its shared memory in the `Global\` namespace, which a process without them may not
//! do. Paxon itself keeps running without them; the helper alone asks for them (UAC).
//!
//! A process started elevated (`ShellExecuteExW`, verb `runas`) cannot inherit pipes for
//! stdin/stdout, so it talks over two named pipes that Paxon creates first:
//! `<name>-requests` (Paxon writes) and `<name>-responses` (Paxon reads), one for each way so
//! that the reading thread and the writing device thread never wait for each other. Each pipe
//! has one instance only, created before the helper starts, takes no remote clients, and its
//! client must be the started process.

use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::ExitStatusExt;
use std::path::Path;
use std::process::ExitStatus;
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_CANCELLED, ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_NOWAIT,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
    SetNamedPipeHandleState,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessId, TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

/// Size of each pipe's buffer.
const BUFFER: u32 = 64 * 1024;

/// Why the helper could not be started elevated.
#[derive(Debug)]
pub enum StartError {
    /// The user said no to the UAC prompt.
    Declined,
    /// Another failure.
    Io(io::Error),
}

impl From<io::Error> for StartError {
    fn from(e: io::Error) -> Self {
        StartError::Io(e)
    }
}

/// The started helper with its two pipes.
pub struct Started {
    pub process: Process,
    /// Paxon writes the requests here.
    pub requests: File,
    /// Paxon reads the responses here.
    pub responses: File,
}

/// A process started by `ShellExecuteExW`: what `std::process::Child` gives for one started by
/// Paxon itself.
pub struct Process(OwnedHandle);

impl Process {
    fn handle(&self) -> HANDLE {
        self.0.as_raw_handle()
    }

    /// The exit status, if the process has ended.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        // SAFETY: a valid process handle
        if unsafe { WaitForSingleObject(self.handle(), 0) } != WAIT_OBJECT_0 {
            return Ok(None);
        }
        let mut code = 0u32;
        // SAFETY: a valid process handle and a place for the code
        if unsafe { GetExitCodeProcess(self.handle(), &mut code) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Some(ExitStatus::from_raw(code)))
    }

    /// Ends the process (as far as the handle allows) and waits a little for it.
    pub fn kill(&mut self) {
        // SAFETY: a valid process handle
        unsafe {
            TerminateProcess(self.handle(), 1);
            WaitForSingleObject(self.handle(), 1000);
        }
    }

    fn id(&self) -> u32 {
        // SAFETY: a valid process handle
        unsafe { GetProcessId(self.handle()) }
    }
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// A named pipe of one instance; it does not wait in `ConnectNamedPipe` until it is connected
/// ([`connect`]). Duplex although each pipe carries one way: `SetNamedPipeHandleState`, which
/// makes it wait again, needs write access to the handle.
fn create_pipe(name: &str) -> io::Result<OwnedHandle> {
    let name = wide(OsStr::new(name));
    let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS;
    // SAFETY: a 0-terminated name; default security (the user, administrators, the system)
    let h = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            mode,
            1,
            BUFFER,
            BUFFER,
            0,
            ptr::null(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a new handle that nothing else owns
    Ok(unsafe { OwnedHandle::from_raw_handle(h) })
}

/// Whether the client has connected to `pipe` (which does not wait).
fn connected(pipe: &OwnedHandle) -> io::Result<bool> {
    // SAFETY: a valid pipe handle; no OVERLAPPED
    if unsafe { ConnectNamedPipe(pipe.as_raw_handle(), ptr::null_mut()) } != 0 {
        return Ok(true);
    }
    // SAFETY: plain call
    match unsafe { GetLastError() } {
        ERROR_PIPE_CONNECTED => Ok(true),
        ERROR_PIPE_LISTENING => Ok(false),
        e => Err(io::Error::from_raw_os_error(e as i32)),
    }
}

/// The connected pipe, waiting in reads and writes from now on, if its client is `process`.
fn connect(pipe: OwnedHandle, process: &Process) -> io::Result<File> {
    let mut client = 0u32;
    // SAFETY: a valid pipe handle and a place for the id
    if unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &mut client) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if client != process.id() {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "foreign pipe client"));
    }
    let mode = PIPE_READMODE_BYTE | PIPE_WAIT;
    // SAFETY: a valid pipe handle and the new mode
    if unsafe { SetNamedPipeHandleState(pipe.as_raw_handle(), &mode, ptr::null(), ptr::null()) }
        == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(File::from(pipe))
}

/// Starts `exe` with `args` and `--pipe <name>`, elevated if `elevate` (else as it is: the
/// tests), and waits up to `limit` for it to open both pipes. Blocks while the UAC prompt is
/// shown.
pub fn start(
    exe: &Path,
    args: &[&str],
    elevate: bool,
    limit: Duration,
) -> Result<Started, StartError> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let name = format!(r"\\.\pipe\paxon-flexnet-{}-{nanos:x}", std::process::id());
    let requests = create_pipe(&format!("{name}-requests"))?;
    let responses = create_pipe(&format!("{name}-responses"))?;

    let mut params: Vec<&str> = args.to_vec();
    params.extend(["--pipe", &name]);
    let params = wide(OsStr::new(&params.join(" ")));
    let file = wide(exe.as_os_str());
    let verb = wide(OsStr::new(if elevate { "runas" } else { "open" }));
    // SAFETY: zero is a valid SHELLEXECUTEINFOW (null pointers and handles)
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_HIDE;
    // SAFETY: the strings live until the call returns
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        // SAFETY: plain call
        let e = unsafe { GetLastError() };
        return Err(if e == ERROR_CANCELLED {
            StartError::Declined
        } else {
            StartError::Io(io::Error::from_raw_os_error(e as i32))
        });
    }
    if info.hProcess.is_null() {
        return Err(io::Error::other("no process handle").into());
    }
    // SAFETY: SEE_MASK_NOCLOSEPROCESS hands the handle over to the caller
    let mut process = Process(unsafe { OwnedHandle::from_raw_handle(info.hProcess) });
    match connect_both(requests, responses, &mut process, Instant::now() + limit) {
        Ok((requests, responses)) => Ok(Started { process, requests, responses }),
        Err(e) => {
            process.kill();
            Err(e.into())
        }
    }
}

/// Waits until `process` has opened both pipes (or has ended, or `end` has come).
fn connect_both(
    requests: OwnedHandle,
    responses: OwnedHandle,
    process: &mut Process,
    end: Instant,
) -> io::Result<(File, File)> {
    let (mut req_ok, mut resp_ok) = (false, false);
    loop {
        req_ok = req_ok || connected(&requests)?;
        resp_ok = resp_ok || connected(&responses)?;
        if req_ok && resp_ok {
            break;
        }
        if let Some(status) = process.try_wait()? {
            return Err(io::Error::other(format!("ended before connecting ({status})")));
        }
        if Instant::now() >= end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(Duration::from_millis(10));
    }
    Ok((connect(requests, process)?, connect(responses, process)?))
}
