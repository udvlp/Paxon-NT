//! The PC/FlexNet kernel as Paxon uses it: the [`Kernel`] trait, the binding of
//! `flxapi32.dll` ([`dll`], Windows only), the pipe protocol between Paxon and its 32-bit helper
//! `paxon-flexnet` ([`proto`], [`serve`]) and an in-memory kernel for tests ([`fake`]).
//!
//! `flxapi32.dll` is a 32-bit DLL. A 64-bit Paxon cannot load it, so it starts the helper (built
//! for i686) and forwards every kernel call through the helper's stdin and stdout.
//!
//! The interface follows FLEXAPI.H/FLEXDRV.H.

#[cfg(windows)]
pub mod dll;
pub mod fake;
pub mod proto;
pub mod serve;

use std::fmt;

/// File name of the kernel DLL.
pub const DLL_NAME: &str = "flxapi32.dll";

/// Why there is no kernel.
#[derive(Debug)]
pub enum KernelError {
    /// The DLL was found nowhere: the paths tried, each with the system's reason ("" if none
    /// was given).
    DllNotFound(String),
    /// The DLL exists, but this 64-bit program cannot load the 32-bit DLL.
    Dll32Bit,
    /// The DLL exists, but its initialisation failed: without administrator rights it cannot
    /// create its shared memory.
    DllInitFailed,
    /// Functions the DLL lacks.
    MissingFunctions(Vec<&'static str>),
    /// A function of the DLL could not be looked up.
    #[cfg(windows)]
    Symbol(libloading::Error),
    /// `ax_init` did not start the kernel.
    NotLoaded,
    /// FlexNet exists on Windows only.
    Unavailable,
}

impl KernelError {
    /// The reason as the helper sends it to Paxon: a code that Paxon puts into words, or the
    /// text where there is none.
    pub fn code(&self) -> String {
        match self {
            KernelError::DllNotFound(tried) if tried.is_empty() => "dll-not-found".into(),
            KernelError::DllNotFound(tried) => format!("dll-not-found:{tried}"),
            KernelError::Dll32Bit => "dll-32bit".into(),
            KernelError::DllInitFailed => "dll-init".into(),
            KernelError::MissingFunctions(names) => format!("missing:{}", names.join("/")),
            KernelError::NotLoaded => "not-loaded".into(),
            KernelError::Unavailable => "unavailable".into(),
            #[cfg(windows)]
            KernelError::Symbol(e) => e.to_string(),
        }
    }
}

impl fmt::Display for KernelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KernelError::DllNotFound(tried) if tried.is_empty() => f.write_str("DLL not found"),
            KernelError::DllNotFound(tried) => write!(f, "DLL not found: {tried}"),
            KernelError::Dll32Bit => {
                write!(f, "{DLL_NAME} is a 32-bit DLL; a 64-bit program cannot load it")
            }
            KernelError::DllInitFailed => {
                write!(f, "{DLL_NAME} failed to initialise (administrator rights needed)")
            }
            KernelError::MissingFunctions(names) => {
                write!(f, "not in the DLL: {}", names.join(" / "))
            }
            #[cfg(windows)]
            KernelError::Symbol(e) => write!(f, "{e}"),
            KernelError::NotLoaded => f.write_str("kernel not loaded"),
            KernelError::Unavailable => f.write_str("FlexNet is available on Windows only"),
        }
    }
}

impl std::error::Error for KernelError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            #[cfg(windows)]
            KernelError::Symbol(e) => Some(e),
            _ => None,
        }
    }
}

/// Most bytes of one I frame.
pub const MAX_INFO: usize = 256;
/// Digipeaters in a kernel frame.
pub const DIGIS: usize = 8;

/// Commands of `l2_bef` (`l2_cmd`).
pub mod cmd {
    pub const START_QSO: u8 = 1;
    pub const SABM_RESP: u8 = 2;
    pub const SABM_DM: u8 = 3;
    pub const STOP_QSO: u8 = 4;
    pub const CANCEL_QSO: u8 = 5;
    pub const KILL_QSO: u8 = 6;
    pub const PACK: u8 = 7;
    pub const CLR_I: u8 = 10;
    pub const INIT_POLL: u8 = 11;
    pub const RESET_TRIES: u8 = 12;
    pub const LINE_MODE: u8 = 14;
    pub const I_ACK: u8 = 15;
    pub const LONG_HOLD: u8 = 18;
}

/// Values of `l2_stat`.
pub mod stat {
    pub const STATE: u8 = 0;
    pub const UNACK: u8 = 1;
    pub const MAX_FRAME: u8 = 2;
    pub const TRIES: u8 = 3;
    pub const FRACK: u8 = 4;
    pub const IDLE_TIME: u8 = 5;
    pub const I_LEN: u8 = 6;
    pub const RX_COUNT: u8 = 9;
}

/// Bits of `l2_state`.
pub const STATE_MASK: u16 = 0x07;
/// Received text waits in the kernel.
pub const STATE_RX_TEXT: u16 = 0x40;

/// The calls of a kernel frame: `src` is the own call, `dest` the other station, `digis` the
/// path between ("DB0XYZ 3", as `strpath` gives it).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FramePath {
    pub src: String,
    pub dest: String,
    pub digis: String,
}

impl FramePath {
    /// The other station and the digipeaters ("DB0ABC DB0XYZ").
    pub fn path(&self) -> String {
        if self.digis.is_empty() {
            self.dest.clone()
        } else {
            format!("{} {}", self.dest, self.digis)
        }
    }
}

/// A monitored frame from the kernel (`l2_get_monitor`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KernelMonitor {
    pub frame_type: u8,
    pub src: String,
    pub dest: String,
    pub digis: Vec<String>,
    /// 1-based index of the next digipeater; the ones before have repeated the frame.
    pub next_digi: u8,
    pub pid: u8,
    pub rx_seq: u8,
    pub ns: u8,
    pub cmd: bool,
    pub pf: bool,
    pub dama: bool,
    /// Sent by this station.
    pub tx: bool,
    pub port: u8,
    pub text: Vec<u8>,
}

/// The FlexNet kernel as the poll loop needs it (the DLL, the helper process, or a fake).
pub trait Kernel {
    /// A frame prepared for a connect (`build_frame`).
    type Frame;

    /// "PC/FlexNet Kernel Version 3.3h"
    fn version(&mut self) -> String;
    /// The digipeater module is loaded (`ax_init` gave 2): one port for everything.
    fn digi(&self) -> bool;
    /// The active radio channels (0..15) and their names (`ch_active`, `get_ident`).
    fn channels(&mut self) -> Vec<(u8, String)>;
    /// `l2_bef`
    fn cmd(&mut self, func: u8, qso: u16);
    /// `l2_stat`
    fn stat(&mut self, func: u8, qso: u16) -> u16;
    /// The calls of a QSO (`l2_get_f`).
    fn frame_path(&mut self, qso: u16) -> Option<FramePath>;
    /// The next received I frame of a QSO (`l2_get_i`); acknowledge it with `I_ACK`.
    fn get_i(&mut self, qso: u16) -> Option<Vec<u8>>;
    /// Room for an I frame of `len` bytes (`l2_ialloc`).
    fn ialloc(&mut self, qso: u16, len: usize) -> bool;
    /// `l2_send_frame` (after `ialloc`).
    fn send_frame(&mut self, qso: u16, data: &[u8]);
    /// A SABM to `call` waiting for an answer: its QSO number, or 0 (`l2_get_sabm`).
    fn get_sabm(&mut self, call: &str) -> u16;
    /// `l2_send_ui`
    fn send_ui(&mut self, src: &str, dest: &str, text: &[u8]) -> bool;
    /// Builds the frame for a connect from `src` to `path` on channel `port`; the kernel does
    /// the routing (`build_frame`).
    fn build_frame(&mut self, src: &str, path: &str, port: u8) -> (Self::Frame, FramePath);
    /// The QSO that already has the frame's calls, or 0 (`l2_get_qnum`).
    fn qso_of(&mut self, frame: &mut Self::Frame) -> u16;
    /// Starts the connect; the new QSO number or 0 (`l2_fconnect`).
    fn connect(&mut self, frame: &mut Self::Frame) -> u16;
    /// Monitor on (all channels, both directions) or off.
    fn set_monitor(&mut self, on: bool);
    /// The monitor is still set (`l2_chk_monitor`).
    fn monitor_active(&mut self) -> bool;
    /// The next monitored frame, acknowledged (`l2_get_monitor`, `l2_ack_monitor`).
    fn next_monitor(&mut self) -> Option<KernelMonitor>;
    /// `ax_exit`
    fn exit(&mut self);
    /// The kernel is lost (the helper process died): the reason. Every call after that does
    /// nothing and returns a neutral value. The DLL itself never fails this way.
    fn failure(&self) -> Option<&(dyn std::error::Error + 'static)> {
        None
    }
}

/// A 0-terminated or plain Latin-1 byte string as text.
pub fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

/// Text as Latin-1 bytes for the kernel; other characters become '?'.
pub fn to_latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
}
