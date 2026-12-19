//! The FlexNet kernel in the helper process `paxon-flexnet` (a 64-bit Paxon cannot load the
//! 32-bit `flxapi32.dll`). Every [`Kernel`] call becomes one request on the helper's stdin and
//! one response on its stdout (`flexnet_api::proto`); the poll loop drives the timing.
//!
//! When the helper dies, hangs or answers nonsense, the kernel is lost: [`Kernel::failure`]
//! names the reason, the poll loop puts the device into the error state and fails the links.
//!
//! A helper started with administrator rights (Windows, [`ProxyKernel::spawn_elevated`])
//! talks over named pipes instead of stdin/stdout (`elevated`).

use std::fmt;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use flexnet_api::proto::{
    DecodeError, PROTOCOL_VERSION, Request, Response, read_message, write_message,
};
use flexnet_api::{FramePath, Kernel, KernelMonitor};

use crate::FlexFault;

/// Environment variable naming the helper (instead of the one next to the program); read in
/// debug builds only ([`HELPER_ENV_READ`]).
pub const HELPER_ENV: &str = "PAXON_FLEXNET_HELPER";
/// Whether [`HELPER_ENV`] is read: in debug builds and with the feature `helper-env` (the tests
/// of flexnet-helper). A shipped program starts no other program than the helper beside it.
pub const HELPER_ENV_READ: bool = cfg!(any(debug_assertions, feature = "helper-env"));
/// File name of the helper.
pub const HELPER_NAME: &str = if cfg!(windows) { "paxon-flexnet.exe" } else { "paxon-flexnet" };
/// Longest wait for the handshake (the helper loads the DLL and starts the kernel).
const HELLO_TIMEOUT: Duration = Duration::from_secs(20);
/// Longest wait for the answer to a kernel call.
const CALL_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the helper may take to end after its stdin closed.
const EXIT_TIMEOUT: Duration = Duration::from_secs(2);

/// The helper: [`HELPER_ENV`] if set (and read, [`HELPER_ENV_READ`]), else `paxon-flexnet.exe`
/// next to the running program.
pub fn helper_path() -> PathBuf {
    let var = if HELPER_ENV_READ { std::env::var_os(HELPER_ENV) } else { None };
    helper_path_from(var)
}

/// The helper named by `var` (the value of [`HELPER_ENV`]), else the one beside the program.
fn helper_path_from(var: Option<std::ffi::OsString>) -> PathBuf {
    if let Some(p) = var.filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join(HELPER_NAME)))
        .unwrap_or_else(|| PathBuf::from(HELPER_NAME))
}

/// A frame built in the helper, known by its id there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProxyFrame(u32);

/// The helper process: started by Paxon itself, or elevated by the shell (Windows).
enum Helper {
    Child(Child),
    #[cfg(windows)]
    Elevated(super::elevated::Process),
    /// Played by a thread of the tests; it counts as ended.
    #[cfg(test)]
    Fake,
}

impl Helper {
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        match self {
            Helper::Child(c) => c.try_wait(),
            #[cfg(windows)]
            Helper::Elevated(p) => p.try_wait(),
            #[cfg(test)]
            Helper::Fake => Ok(Some(ExitStatus::default())),
        }
    }

    fn kill(&mut self) {
        match self {
            Helper::Child(c) => {
                let _ = c.kill();
                let _ = c.wait();
            }
            #[cfg(windows)]
            Helper::Elevated(p) => p.kill(),
            #[cfg(test)]
            Helper::Fake => {}
        }
    }
}

/// The kernel behind the pipe of a running helper.
pub struct ProxyKernel {
    helper: Helper,
    /// The helper's stdin, or its request pipe.
    requests: Option<Box<dyn Write + Send>>,
    /// Messages from the helper's stdout (or its response pipe), read by a thread of their own
    /// so that a hanging helper cannot block the device thread.
    responses: Receiver<io::Result<Vec<u8>>>,
    timeout: Duration,
    digi: bool,
    failed: Option<HelperError>,
}

/// Why the helper gives no kernel, or why the kernel behind it is lost.
#[derive(Debug)]
pub enum HelperError {
    /// The helper program does not exist.
    NotFound { exe: PathBuf, source: io::Error },
    /// The helper could not be started.
    Start(io::Error),
    /// The user declined the administrator rights the helper asked for (UAC).
    Declined,
    /// The thread that reads the helper's answers could not be started.
    Thread(io::Error),
    /// The helper speaks another protocol version.
    Version(u32),
    /// The helper has no kernel; the reason it gives (`KernelError::code`, or a text).
    Kernel(String),
    /// The helper could not read a request; its message.
    Refused(String),
    /// An answer that cannot be decoded.
    Decode(DecodeError),
    /// An answer of the wrong kind.
    Unexpected(Box<Response>),
    /// The helper has ended unasked.
    Crashed(ExitStatus),
    /// No answer in time.
    NoAnswer,
}

impl HelperError {
    /// The failure as the status of the device shows it.
    pub fn fault(&self) -> FlexFault {
        match self {
            HelperError::NotFound { exe, .. } => {
                FlexFault::HelperNotFound(exe.display().to_string())
            }
            HelperError::Start(e) => FlexFault::HelperStart(e.to_string()),
            HelperError::Declined => FlexFault::HelperDeclined,
            HelperError::Thread(e) => FlexFault::Other(e.to_string()),
            HelperError::Version(v) => FlexFault::HelperVersion(*v),
            HelperError::Kernel(reason) => FlexFault::from_code(reason),
            HelperError::Refused(e) => FlexFault::from_refusal(e),
            HelperError::Decode(e) => FlexFault::HelperInvalid(e.0.clone()),
            HelperError::Unexpected(r) => FlexFault::HelperUnexpected(format!("{r:?}")),
            HelperError::Crashed(status) => match status.code() {
                // Windows exception codes (0xC0000005) read better in hex
                Some(c) if !(0..=255).contains(&c) => {
                    FlexFault::HelperCrashed(format!("{:#010X}", c as u32))
                }
                Some(c) => FlexFault::HelperCrashed(c.to_string()),
                // killed by a signal (Unix)
                None => FlexFault::HelperKilled(status.to_string()),
            },
            HelperError::NoAnswer => FlexFault::HelperNoAnswer,
        }
    }
}

impl fmt::Display for HelperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fault().fmt(f)
    }
}

impl std::error::Error for HelperError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            HelperError::NotFound { source: e, .. }
            | HelperError::Start(e)
            | HelperError::Thread(e) => Some(e),
            HelperError::Decode(e) => Some(e),
            _ => None,
        }
    }
}

/// What broke the pipe.
enum Loss {
    /// Write or read failed: the helper has ended.
    Pipe,
    Timeout,
    /// The helper answered something it should not have.
    Protocol(HelperError),
}

impl ProxyKernel {
    /// Starts the helper `exe` with `args` and does the handshake; the error becomes the
    /// device error (helper missing, DLL not found, …).
    pub fn spawn(exe: &Path, args: &[&str]) -> Result<ProxyKernel, HelperError> {
        let mut cmd = Command::new(exe);
        cmd.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                HelperError::NotFound { exe: exe.to_path_buf(), source: e }
            } else {
                HelperError::Start(e)
            }
        })?;
        let stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");
        Self::connect(Helper::Child(child), Box::new(stdin), Box::new(stdout))
    }

    /// Starts the helper `exe` with `args` through the shell, with administrator rights if
    /// `elevate` (one UAC prompt; this blocks while it is shown), talking over named pipes,
    /// and does the handshake.
    #[cfg(windows)]
    pub fn spawn_elevated(
        exe: &Path,
        args: &[&str],
        elevate: bool,
    ) -> Result<ProxyKernel, HelperError> {
        use super::elevated::{StartError, start};
        if !exe.is_file() {
            let source = io::ErrorKind::NotFound.into();
            return Err(HelperError::NotFound { exe: exe.to_path_buf(), source });
        }
        match start(exe, args, elevate, HELLO_TIMEOUT) {
            Ok(s) => Self::connect(
                Helper::Elevated(s.process),
                Box::new(s.requests),
                Box::new(s.responses),
            ),
            Err(StartError::Declined) => Err(HelperError::Declined),
            Err(StartError::Io(e)) => Err(HelperError::Start(e)),
        }
    }

    /// The handshake with a started helper: requests go to `requests`, the answers come from
    /// `responses`.
    fn connect(
        helper: Helper,
        requests: Box<dyn Write + Send>,
        mut responses: Box<dyn Read + Send>,
    ) -> Result<ProxyKernel, HelperError> {
        let (tx, rx) = mpsc::channel();
        // the helper must not outlive a failed start
        let mut helper = helper;
        let reader = thread::Builder::new().name("flexnet-pipe".to_string()).spawn(move || {
            loop {
                let m = match read_message(&mut responses) {
                    Ok(Some(b)) => Ok(b),
                    Ok(None) => Err(io::ErrorKind::UnexpectedEof.into()),
                    Err(e) => Err(e),
                };
                let end = m.is_err();
                if tx.send(m).is_err() || end {
                    break;
                }
            }
        });
        if let Err(e) = reader {
            helper.kill();
            return Err(HelperError::Thread(e));
        }
        let mut k = ProxyKernel {
            helper,
            requests: Some(requests),
            responses: rx,
            timeout: HELLO_TIMEOUT,
            digi: false,
            failed: None,
        };
        let hello = k.request(Request::Hello { version: PROTOCOL_VERSION });
        k.timeout = CALL_TIMEOUT;
        match hello {
            Some(Response::Hello { version: PROTOCOL_VERSION, kernel }) => {
                k.digi = kernel.map_err(HelperError::Kernel)?;
                Ok(k)
            }
            Some(Response::Hello { version, .. }) => Err(HelperError::Version(version)),
            Some(other) => Err(HelperError::Unexpected(Box::new(other))),
            None => Err(k.failed.take().unwrap_or(HelperError::NoAnswer)),
        }
    }

    /// One call; None when the kernel is (now) lost.
    fn request(&mut self, r: Request) -> Option<Response> {
        if self.failed.is_some() {
            return None;
        }
        let Some(requests) = self.requests.as_mut() else {
            self.lose(Loss::Pipe);
            return None;
        };
        if write_message(requests, &r.encode()).is_err() {
            self.lose(Loss::Pipe);
            return None;
        }
        match self.responses.recv_timeout(self.timeout) {
            Ok(Ok(body)) => match Response::decode(&body) {
                Ok(Response::Error(e)) => {
                    self.lose(Loss::Protocol(HelperError::Refused(e)));
                    None
                }
                Ok(resp) => Some(resp),
                Err(e) => {
                    self.lose(Loss::Protocol(HelperError::Decode(e)));
                    None
                }
            },
            Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => {
                self.lose(Loss::Pipe);
                None
            }
            Err(RecvTimeoutError::Timeout) => {
                self.lose(Loss::Timeout);
                None
            }
        }
    }

    /// A call whose answer `f` takes apart; another kind of answer loses the kernel.
    fn call<T: Default>(
        &mut self,
        r: Request,
        f: impl FnOnce(Response) -> Result<T, Response>,
    ) -> T {
        match self.request(r).map(f) {
            Some(Ok(v)) => v,
            Some(Err(other)) => {
                self.lose(Loss::Protocol(HelperError::Unexpected(Box::new(other))));
                T::default()
            }
            None => T::default(),
        }
    }

    fn unit(&mut self, r: Request) {
        self.call(r, |a| match a {
            Response::Unit => Ok(()),
            a => Err(a),
        })
    }

    fn flag(&mut self, r: Request) -> bool {
        self.call(r, |a| match a {
            Response::Bool(v) => Ok(v),
            a => Err(a),
        })
    }

    fn number(&mut self, r: Request) -> u16 {
        self.call(r, |a| match a {
            Response::U16(v) => Ok(v),
            a => Err(a),
        })
    }

    /// The kernel is lost: the helper is ended and the reason kept for [`Kernel::failure`].
    fn lose(&mut self, loss: Loss) {
        // closing stdin ends a helper that still runs
        self.requests = None;
        let error = match loss {
            Loss::Pipe => match self.wait(Duration::from_secs(1)) {
                Some(status) => HelperError::Crashed(status),
                None => {
                    self.kill();
                    HelperError::NoAnswer
                }
            },
            Loss::Timeout => {
                self.kill();
                HelperError::NoAnswer
            }
            Loss::Protocol(e) => {
                self.kill();
                e
            }
        };
        self.failed = Some(error);
    }

    /// Waits up to `limit` for the helper to end.
    fn wait(&mut self, limit: Duration) -> Option<ExitStatus> {
        let end = Instant::now() + limit;
        loop {
            match self.helper.try_wait() {
                Ok(Some(s)) => return Some(s),
                Ok(None) if Instant::now() < end => thread::sleep(Duration::from_millis(10)),
                _ => return None,
            }
        }
    }

    fn kill(&mut self) {
        self.helper.kill();
    }
}

impl Drop for ProxyKernel {
    fn drop(&mut self) {
        // the helper ends when its stdin closes
        self.requests = None;
        if self.wait(EXIT_TIMEOUT).is_none() {
            self.kill();
        }
    }
}

impl Kernel for ProxyKernel {
    type Frame = ProxyFrame;

    fn version(&mut self) -> String {
        self.call(Request::Version, |a| match a {
            Response::Text(s) => Ok(s),
            a => Err(a),
        })
    }

    fn digi(&self) -> bool {
        self.digi
    }

    fn channels(&mut self) -> Vec<(u8, String)> {
        self.call(Request::Channels, |a| match a {
            Response::Channels(v) => Ok(v),
            a => Err(a),
        })
    }

    fn cmd(&mut self, func: u8, qso: u16) {
        self.unit(Request::Cmd { func, qso })
    }

    fn stat(&mut self, func: u8, qso: u16) -> u16 {
        self.number(Request::Stat { func, qso })
    }

    fn frame_path(&mut self, qso: u16) -> Option<FramePath> {
        self.call(Request::FramePath { qso }, |a| match a {
            Response::Path(p) => Ok(p),
            a => Err(a),
        })
    }

    fn get_i(&mut self, qso: u16) -> Option<Vec<u8>> {
        self.call(Request::GetI { qso }, |a| match a {
            Response::Data(d) => Ok(d),
            a => Err(a),
        })
    }

    fn ialloc(&mut self, qso: u16, len: usize) -> bool {
        let len = u32::try_from(len).unwrap_or(u32::MAX);
        self.flag(Request::Ialloc { qso, len })
    }

    fn send_frame(&mut self, qso: u16, data: &[u8]) {
        self.unit(Request::SendFrame { qso, data: data.to_vec() })
    }

    fn get_sabm(&mut self, call: &str) -> u16 {
        self.number(Request::GetSabm { call: call.to_string() })
    }

    fn send_ui(&mut self, src: &str, dest: &str, text: &[u8]) -> bool {
        self.flag(Request::SendUi {
            src: src.to_string(),
            dest: dest.to_string(),
            text: text.to_vec(),
        })
    }

    fn build_frame(&mut self, src: &str, path: &str, port: u8) -> (ProxyFrame, FramePath) {
        let r = Request::BuildFrame { src: src.to_string(), path: path.to_string(), port };
        // a lost kernel gives frame 0, which the helper never hands out
        let (id, path) = self.call(r, |a| match a {
            Response::Frame { id, path } => Ok((id, path)),
            a => Err(a),
        });
        (ProxyFrame(id), path)
    }

    fn qso_of(&mut self, frame: &mut ProxyFrame) -> u16 {
        self.number(Request::QsoOf { frame: frame.0 })
    }

    fn connect(&mut self, frame: &mut ProxyFrame) -> u16 {
        self.number(Request::Connect { frame: frame.0 })
    }

    fn set_monitor(&mut self, on: bool) {
        self.unit(Request::SetMonitor { on })
    }

    fn monitor_active(&mut self) -> bool {
        self.flag(Request::MonitorActive)
    }

    fn next_monitor(&mut self) -> Option<KernelMonitor> {
        self.call(Request::NextMonitor, |a| match a {
            Response::Monitor(m) => Ok(m),
            a => Err(a),
        })
    }

    fn exit(&mut self) {
        self.unit(Request::Exit)
    }

    fn failure(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.failed.as_ref().map(|e| e as _)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_helper() {
        let p = Path::new("does-not-exist").join(HELPER_NAME);
        let e = ProxyKernel::spawn(&p, &[]).err().unwrap();
        assert!(matches!(e, HelperError::NotFound { .. }), "{e:?}");
        assert!(matches!(e.fault(), FlexFault::HelperNotFound(_)), "{e}");
    }

    #[test]
    fn default_path_is_next_to_the_program() {
        if !HELPER_ENV_READ || std::env::var_os(HELPER_ENV).is_none() {
            let p = helper_path();
            assert_eq!(p.file_name().unwrap(), HELPER_NAME);
            assert_eq!(p.parent(), std::env::current_exe().unwrap().parent());
        }
    }

    #[test]
    fn variable_names_the_helper_in_debug_builds_only() {
        assert_eq!(HELPER_ENV_READ, cfg!(any(debug_assertions, feature = "helper-env")));
        assert_eq!(helper_path_from(Some("x/helper".into())), Path::new("x/helper"));
        let beside = helper_path_from(None);
        assert_eq!(helper_path_from(Some("".into())), beside);
        assert_eq!(beside.parent(), std::env::current_exe().unwrap().parent());
    }

    /// A helper played by a thread: it answers the handshake with protocol `version`, every
    /// later request as `answer` says (the body of the answer; None: no answer).
    fn fake(
        version: u32,
        answer: impl Fn(Request) -> Option<Vec<u8>> + Send + 'static,
    ) -> Result<ProxyKernel, HelperError> {
        let (mut requests, to_helper) = io::pipe().unwrap();
        let (from_helper, mut responses) = io::pipe().unwrap();
        thread::spawn(move || {
            // ends when the kernel closes the pipe
            while let Ok(Some(body)) = read_message(&mut requests) {
                let reply = match Request::decode(&body) {
                    Ok(Request::Hello { .. }) => {
                        Some(Response::Hello { version, kernel: Ok(false) }.encode())
                    }
                    Ok(r) => answer(r),
                    Err(_) => break,
                };
                if let Some(b) = reply
                    && write_message(&mut responses, &b).is_err()
                {
                    break;
                }
            }
        });
        ProxyKernel::connect(Helper::Fake, Box::new(to_helper), Box::new(from_helper))
    }

    /// The failure of a lost kernel as the device shows it.
    fn fault(k: &ProxyKernel) -> FlexFault {
        let e = k.failure().expect("lost");
        e.downcast_ref::<HelperError>().expect("a helper error").fault()
    }

    /// Answers of the right kind are taken; one of another kind loses the kernel, which asks
    /// the helper nothing more.
    #[test]
    fn answer_of_the_wrong_kind_loses_the_kernel() {
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut k = fake(PROTOCOL_VERSION, {
            let asked = std::sync::Arc::clone(&asked);
            move |r| {
                let a = match r {
                    Request::Stat { .. } => Response::U16(5),
                    _ => Response::Unit,
                };
                asked.lock().unwrap().push(r);
                Some(a.encode())
            }
        })
        .unwrap();
        assert!(!k.digi());
        assert_eq!(k.stat(1, 3), 5);
        assert!(k.failure().is_none());
        // the version is a text, not `Unit`
        assert_eq!(k.version(), "");
        assert_eq!(fault(&k), FlexFault::HelperUnexpected("Unit".into()));
        assert_eq!(k.stat(1, 3), 0);
        assert_eq!(*asked.lock().unwrap(), [Request::Stat { func: 1, qso: 3 }, Request::Version]);
    }

    /// The helper could not read a request (`Response::Error`): the kernel is lost with its
    /// message.
    #[test]
    fn error_answer_loses_the_kernel() {
        let mut k =
            fake(PROTOCOL_VERSION, |_| Some(Response::Error("kaputt".into()).encode())).unwrap();
        assert_eq!(k.get_sabm("DL1XYZ"), 0);
        assert_eq!(fault(&k), FlexFault::Helper("kaputt".into()));
    }

    /// An answer that does not decode loses the kernel.
    #[test]
    fn garbage_loses_the_kernel() {
        let mut k = fake(PROTOCOL_VERSION, |_| Some(vec![0xFF, 0x00, 0x13])).unwrap();
        assert!(!k.monitor_active());
        assert!(matches!(fault(&k), FlexFault::HelperInvalid(_)), "{}", fault(&k));
    }

    /// No answer within the call's time loses the kernel.
    #[test]
    fn no_answer_loses_the_kernel() {
        let mut k = fake(PROTOCOL_VERSION, |_| None).unwrap();
        assert_eq!(k.timeout, CALL_TIMEOUT);
        k.timeout = Duration::from_millis(50);
        let begun = Instant::now();
        assert_eq!(k.frame_path(3), None);
        assert!(begun.elapsed() >= k.timeout, "{:?}", begun.elapsed());
        assert!(begun.elapsed() < Duration::from_secs(1), "{:?}", begun.elapsed());
        assert_eq!(fault(&k), FlexFault::HelperNoAnswer);
        // nothing is waited for any more
        let begun = Instant::now();
        assert_eq!(k.stat(1, 3), 0);
        assert!(begun.elapsed() < k.timeout, "{:?}", begun.elapsed());
    }

    /// A helper of another protocol version gives no kernel.
    #[test]
    fn other_protocol_version_is_refused() {
        let e = fake(PROTOCOL_VERSION + 1, |_| None).err().expect("refused");
        assert!(matches!(e, HelperError::Version(v) if v == PROTOCOL_VERSION + 1), "{e:?}");
        assert_eq!(e.fault(), FlexFault::HelperVersion(PROTOCOL_VERSION + 1));
    }

    fn crashed(status: ExitStatus) -> FlexFault {
        HelperError::Crashed(status).fault()
    }

    fn code(c: &str) -> FlexFault {
        FlexFault::HelperCrashed(c.into())
    }

    #[test]
    fn exit_codes() {
        #[cfg(windows)]
        {
            use std::os::windows::process::ExitStatusExt;
            assert_eq!(crashed(ExitStatus::from_raw(0xC000_0005)), code("0xC0000005"));
            assert_eq!(crashed(ExitStatus::from_raw(3)), code("3"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(crashed(ExitStatus::from_raw(3 << 8)), code("3"));
            let killed = ExitStatus::from_raw(9);
            assert_eq!(crashed(killed), FlexFault::HelperKilled(killed.to_string()));
        }
    }
}
