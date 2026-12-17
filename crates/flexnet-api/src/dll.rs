//! `flxapi32.dll`, loaded at run time (Windows only). The DLL is 32-bit: only a 32-bit
//! process can load it (a 32-bit Paxon, or the helper `paxon-flexnet` for a 64-bit Paxon).

use std::ffi::{CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::ptr;

use libloading::Library;

pub use crate::DLL_NAME;
use crate::{DIGIS, FramePath, Kernel, KernelError, KernelMonitor, MAX_INFO};

const FLXCALL: usize = 7;
const STRCALLLEN: usize = 16;
const STRPATHLEN: usize = 131;
const MAXTEXT: usize = 300;

/// `TFrame` (FLEXAPI.H)
#[repr(C, packed)]
pub struct Frame {
    dest: [u8; FLXCALL],
    source: [u8; FLXCALL],
    digis: u8,
    nextdigi: u8,
    channel: u8,
    axv2: u8,
    pid: u8,
    frame_type: u8,
    cmd: u8,
    pf: u8,
    rx_seq: u8,
    ns: u8,
    dama: u8,
    tx: u8,
    txdel: u8,
    reserved: [u8; 3],
    textlen: u16,
    text: *const u8,
    qsonum: u16,
    partner_num: u16,
    digi: [[u8; FLXCALL]; DIGIS],
}

/// `TInfo`
#[repr(C, packed)]
struct Info {
    len: i16,
    pid: u8,
    text: [u8; MAXTEXT],
}

/// The text of an info block of the kernel. Only the header and `len` bytes of text are
/// read: the kernel vouches for no more (Paxon reads `PI^.Len` bytes as well).
///
/// # Safety
/// `p` points to the header of an info block followed by the text its `len` gives (at most
/// [`MAXTEXT`] bytes are read).
unsafe fn info_text(p: *const Info) -> Vec<u8> {
    // SAFETY: the header is readable; the text follows it with the length read first
    unsafe {
        let len = (&raw const (*p).len).read_unaligned();
        let n = (len.max(0) as usize).min(MAXTEXT);
        std::slice::from_raw_parts((&raw const (*p).text).cast::<u8>(), n).to_vec()
    }
}

/// The text of a monitor frame; a length beyond what a frame can carry is cut to
/// [`MAXTEXT`].
///
/// # Safety
/// `text` is null or points to `len` bytes, [`MAXTEXT`] at least if `len` is larger.
unsafe fn frame_text(text: *const u8, len: u16) -> Vec<u8> {
    if text.is_null() || len == 0 {
        return Vec::new();
    }
    // SAFETY: as the caller vouches
    unsafe { std::slice::from_raw_parts(text, usize::from(len).min(MAXTEXT)).to_vec() }
}

/// `TTrace`
#[repr(C, packed)]
struct Trace {
    ch_mask: u16,
    type_filter: u8,
    trxfilter: u8,
    call: [u8; FLXCALL],
    handle: u16,
}

/// Every name Paxon requires of the DLL.
const NAMES: &[&str] = &[
    "ax_init",
    "ax_exit",
    "l2_version",
    "l2_connect",
    "l2_check_path",
    "l2_get_sabm",
    "l2_send_ui",
    "l2_get_ui",
    "l2_ialloc",
    "l2_printf",
    "l2_puts",
    "l2_send_char",
    "l2_get_i",
    "l2_get_f",
    "get_tic",
    "appl_watchdog",
    "l2_set_monitor",
    "l2_clr_monitor",
    "l2_chk_monitor",
    "l2_get_monitor",
    "l2_ack_monitor",
    "strcall",
    "strpath",
    "build_call",
    "build_frame",
    "l2_send_f",
    "l2_fconnect",
    "l2_send_frame",
    "l2_get_qnum",
    "l2_bef",
    "l2_stat",
    "l2_set_pid",
    "ch_state",
    "ch_active",
    "set_chmode",
    "set_txdelay",
    "calibrate",
    "get_chbaud",
    "get_chmode",
    "get_txdelay",
    "get_ident",
    "get_stat",
    "set_debug_mode",
    "flxdbg",
];

type FnU8 = unsafe extern "C" fn() -> u8;
type FnVoid = unsafe extern "C" fn();
type FnStr = unsafe extern "C" fn() -> *const c_char;
type FnCallQso = unsafe extern "C" fn(*const c_char) -> u16;
type FnSendUi = unsafe extern "C" fn(*const c_char, *const c_char, u8, u8, u16, *const u8) -> u8;
type FnIalloc = unsafe extern "C" fn(u16, i16) -> i8;
type FnGetI = unsafe extern "C" fn(u16) -> *const Info;
type FnGetF = unsafe extern "C" fn(u16) -> *const Frame;
type FnSetMonitor = unsafe extern "C" fn(*mut Trace) -> u8;
type FnGetMonitor = unsafe extern "C" fn() -> *const Frame;
type FnStrCall = unsafe extern "C" fn(*mut c_char, *const u8) -> *mut c_char;
type FnStrPath = unsafe extern "C" fn(*mut c_char, *const Frame) -> *mut c_char;
type FnBuildFrame = unsafe extern "C" fn(*mut Frame, *const c_char, *const c_char);
type FnFrameQso = unsafe extern "C" fn(*mut Frame) -> u16;
type FnSendFrame = unsafe extern "C" fn(u16, *mut Info);
type FnBef = unsafe extern "C" fn(u8, u16);
type FnStat = unsafe extern "C" fn(u8, u16) -> u16;
type FnChannel = unsafe extern "C" fn(u8) -> u8;
type FnIdent = unsafe extern "C" fn(u8) -> *const c_char;

pub struct Dll {
    ax_init: FnU8,
    ax_exit: FnU8,
    l2_version: FnStr,
    l2_get_sabm: FnCallQso,
    l2_send_ui: FnSendUi,
    l2_ialloc: FnIalloc,
    l2_get_i: FnGetI,
    l2_get_f: FnGetF,
    l2_set_monitor: FnSetMonitor,
    l2_clr_monitor: FnVoid,
    l2_chk_monitor: FnU8,
    l2_get_monitor: FnGetMonitor,
    l2_ack_monitor: FnVoid,
    strcall: FnStrCall,
    strpath: FnStrPath,
    build_frame: FnBuildFrame,
    l2_fconnect: FnFrameQso,
    l2_send_frame: FnSendFrame,
    l2_get_qnum: FnFrameQso,
    l2_bef: FnBef,
    l2_stat: FnStat,
    ch_active: FnChannel,
    get_ident: FnIdent,
    digi: bool,
    // last: the functions above point into it
    _lib: Library,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `HKEY_LOCAL_MACHINE\Software\FlexNet`, value `Home`.
fn registry_home() -> Option<PathBuf> {
    type RegGetValueW = unsafe extern "system" fn(
        isize,
        *const u16,
        *const u16,
        u32,
        *mut u32,
        *mut c_void,
        *mut u32,
    ) -> i32;
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 2;
    // SAFETY: advapi32 is a system DLL; RegGetValueW has this signature
    unsafe {
        let lib = Library::new("advapi32.dll").ok()?;
        let f = lib.get::<RegGetValueW>(b"RegGetValueW\0").ok()?;
        let key = wide(r"Software\FlexNet");
        let value = wide("Home");
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let r = f(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        );
        if r != 0 {
            return None;
        }
        let n = (len as usize / 2).min(buf.len());
        let s = String::from_utf16_lossy(&buf[..n]);
        let s = s.trim_end_matches('\0');
        (!s.is_empty()).then(|| PathBuf::from(s))
    }
}

/// Where Paxon looks for the DLL: the FlexNet home in the registry, the directory in the
/// environment variable `flexnet`, the search path.
fn candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(home) = registry_home() {
        v.push(home.join(DLL_NAME));
    }
    if let Some(dir) = std::env::var_os("flexnet").filter(|d| !d.is_empty()) {
        v.push(Path::new(&dir).join(DLL_NAME));
    }
    v.push(PathBuf::from(DLL_NAME));
    v
}

fn c_string(s: &str) -> CString {
    CString::new(crate::to_latin1(s)).unwrap_or_default()
}

/// A 0-terminated Latin-1 string.
///
/// # Safety
/// `p` is null or points to a 0-terminated string.
unsafe fn from_c(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: as the caller promises
    let b = unsafe { std::ffi::CStr::from_ptr(p) }.to_bytes();
    crate::latin1(b)
}

/// Whether this process may create objects in the `Global\` namespace (privilege
/// SeCreateGlobalPrivilege: administrators and services). The DLL creates its shared memory
/// there when it loads; without the right it fails and shows its own message box ("Init
/// Error 24"), which a test beforehand spares.
fn may_create_global_objects() -> bool {
    type CreateFileMappingW =
        unsafe extern "system" fn(isize, *const c_void, u32, u32, u32, *const u16) -> isize;
    type CloseHandle = unsafe extern "system" fn(isize) -> i32;
    const INVALID_HANDLE_VALUE: isize = -1;
    const PAGE_READWRITE: u32 = 0x04;
    // SAFETY: kernel32 is a system DLL; the functions have these signatures; the name is
    // 0-terminated
    unsafe {
        let Ok(kernel) = Library::new("kernel32.dll") else { return true };
        let Ok(create) = kernel.get::<CreateFileMappingW>(b"CreateFileMappingW\0") else {
            return true;
        };
        let Ok(close) = kernel.get::<CloseHandle>(b"CloseHandle\0") else { return true };
        let name = wide(&format!(r"Global\paxon-flexnet-test-{}", std::process::id()));
        let h = create(INVALID_HANDLE_VALUE, ptr::null(), PAGE_READWRITE, 0, 4096, name.as_ptr());
        if h == 0 {
            return false;
        }
        close(h);
        true
    }
}

impl Dll {
    /// Loads the DLL and looks up its functions.
    pub fn load() -> Result<Dll, KernelError> {
        /// ERROR_DLL_INIT_FAILED (the DLL's entry point refused to load), as libloading's
        /// `WindowsError` shows its code: only `Debug` gives it out
        const DLL_INIT_FAILED: &str = "1114";
        let candidates = candidates();
        // (a 64-bit process cannot load the DLL anyway: Dll32Bit below)
        if cfg!(target_pointer_width = "32")
            && candidates.iter().any(|p| p.is_file())
            && !may_create_global_objects()
        {
            return Err(KernelError::DllInitFailed);
        }
        let mut found_file = false;
        let mut init_failed = false;
        let mut lib = None;
        // each path tried, with the system's reason
        let mut tried = Vec::new();
        for p in candidates {
            found_file |= p.is_file();
            // SAFETY: loading the FlexNet DLL runs its initialisation, as in Paxon
            match unsafe { Library::new(&p) } {
                Ok(l) => {
                    lib = Some(l);
                    break;
                }
                Err(libloading::Error::LoadLibraryExW { source }) => {
                    init_failed |= format!("{source:?}") == DLL_INIT_FAILED;
                    tried.push(format!("{}: {source}", p.display()));
                }
                Err(e) => tried.push(format!("{}: {e}", p.display())),
            }
        }
        let Some(lib) = lib else {
            return Err(if found_file && cfg!(target_pointer_width = "64") {
                KernelError::Dll32Bit
            } else if init_failed {
                // It creates its shared memory in the Global\ namespace, which needs
                // administrator rights.
                KernelError::DllInitFailed
            } else {
                KernelError::DllNotFound(tried.join("; "))
            });
        };
        let missing: Vec<&'static str> = NAMES
            .iter()
            .copied()
            .filter(|n| {
                let name = format!("{n}\0");
                // SAFETY: only looks the name up
                unsafe { lib.get::<*const c_void>(name.as_bytes()) }.is_err()
            })
            .collect();
        if !missing.is_empty() {
            // an incomplete DLL is not kept loaded
            return Err(KernelError::MissingFunctions(missing));
        }
        // SAFETY: the names exist; the types follow FLEXAPI.H (cdecl)
        unsafe {
            macro_rules! f {
                ($name:literal, $t:ty) => {
                    *lib.get::<$t>(concat!($name, "\0").as_bytes()).map_err(KernelError::Symbol)?
                };
            }
            Ok(Dll {
                ax_init: f!("ax_init", FnU8),
                ax_exit: f!("ax_exit", FnU8),
                l2_version: f!("l2_version", FnStr),
                l2_get_sabm: f!("l2_get_sabm", FnCallQso),
                l2_send_ui: f!("l2_send_ui", FnSendUi),
                l2_ialloc: f!("l2_ialloc", FnIalloc),
                l2_get_i: f!("l2_get_i", FnGetI),
                l2_get_f: f!("l2_get_f", FnGetF),
                l2_set_monitor: f!("l2_set_monitor", FnSetMonitor),
                l2_clr_monitor: f!("l2_clr_monitor", FnVoid),
                l2_chk_monitor: f!("l2_chk_monitor", FnU8),
                l2_get_monitor: f!("l2_get_monitor", FnGetMonitor),
                l2_ack_monitor: f!("l2_ack_monitor", FnVoid),
                strcall: f!("strcall", FnStrCall),
                strpath: f!("strpath", FnStrPath),
                build_frame: f!("build_frame", FnBuildFrame),
                l2_fconnect: f!("l2_fconnect", FnFrameQso),
                l2_send_frame: f!("l2_send_frame", FnSendFrame),
                l2_get_qnum: f!("l2_get_qnum", FnFrameQso),
                l2_bef: f!("l2_bef", FnBef),
                l2_stat: f!("l2_stat", FnStat),
                ch_active: f!("ch_active", FnChannel),
                get_ident: f!("get_ident", FnIdent),
                digi: false,
                _lib: lib,
            })
        }
    }

    /// `ax_init`: 1 kernel, 2 kernel with digipeater module.
    pub fn init(mut self) -> Result<Dll, KernelError> {
        // SAFETY: a function of the loaded DLL
        let n = unsafe { (self.ax_init)() };
        if n < 1 {
            return Err(KernelError::NotLoaded);
        }
        self.digi = n == 2;
        Ok(self)
    }

    /// A call in the kernel's format as text (`strcall`).
    fn call(&self, flexcall: &[u8; FLXCALL]) -> String {
        let mut buf = [0 as c_char; STRCALLLEN + 16];
        // SAFETY: the buffer is longer than STRCALLLEN
        unsafe {
            (self.strcall)(buf.as_mut_ptr(), flexcall.as_ptr());
            from_c(buf.as_ptr())
        }
    }

    /// The calls of a frame the kernel owns or we built.
    ///
    /// # Safety
    /// `f` points to a valid frame.
    unsafe fn path_of(&self, f: *const Frame) -> FramePath {
        // SAFETY: as the caller promises; packed, so copied unaligned
        let fr = unsafe { ptr::read_unaligned(f) };
        let mut buf = [0 as c_char; STRPATHLEN + 16];
        // SAFETY: the buffer is longer than STRPATHLEN
        let digis = unsafe {
            (self.strpath)(buf.as_mut_ptr(), f);
            from_c(buf.as_ptr())
        };
        FramePath { src: self.call(&fr.source), dest: self.call(&fr.dest), digis }
    }
}

impl Kernel for Dll {
    type Frame = Box<Frame>;

    fn version(&mut self) -> String {
        // SAFETY: a function of the loaded DLL, returns a string or null
        let s = unsafe { from_c((self.l2_version)()) };
        if s.is_empty() { "?".to_string() } else { s }
    }

    fn digi(&self) -> bool {
        self.digi
    }

    fn channels(&mut self) -> Vec<(u8, String)> {
        let mut v = Vec::new();
        for n in 0..16u8 {
            // SAFETY: functions of the loaded DLL
            unsafe {
                if (self.ch_active)(n) != 0 {
                    let p = (self.get_ident)(n);
                    if p.is_null() {
                        break;
                    }
                    v.push((n, from_c(p)));
                }
            }
        }
        v
    }

    fn cmd(&mut self, func: u8, qso: u16) {
        // SAFETY: a function of the loaded DLL
        unsafe { (self.l2_bef)(func, qso) }
    }

    fn stat(&mut self, func: u8, qso: u16) -> u16 {
        // SAFETY: a function of the loaded DLL
        unsafe { (self.l2_stat)(func, qso) }
    }

    fn frame_path(&mut self, qso: u16) -> Option<FramePath> {
        // SAFETY: the kernel gives a frame or null
        unsafe {
            let f = (self.l2_get_f)(qso);
            (!f.is_null()).then(|| self.path_of(f))
        }
    }

    fn get_i(&mut self, qso: u16) -> Option<Vec<u8>> {
        // SAFETY: the kernel gives an info block or null
        unsafe {
            let p = (self.l2_get_i)(qso);
            (!p.is_null()).then(|| info_text(p))
        }
    }

    fn ialloc(&mut self, qso: u16, len: usize) -> bool {
        // SAFETY: a function of the loaded DLL
        unsafe { (self.l2_ialloc)(qso, len.min(MAX_INFO) as i16) != 0 }
    }

    fn send_frame(&mut self, qso: u16, data: &[u8]) {
        let n = data.len().min(MAX_INFO);
        let mut info = Info { len: n as i16, pid: 0xF0, text: [0; MAXTEXT] };
        info.text[..n].copy_from_slice(&data[..n]);
        // SAFETY: a function of the loaded DLL; info lives across the call
        unsafe { (self.l2_send_frame)(qso, &mut info) }
    }

    fn get_sabm(&mut self, call: &str) -> u16 {
        let c = c_string(call);
        // SAFETY: a function of the loaded DLL
        unsafe { (self.l2_get_sabm)(c.as_ptr()) }
    }

    fn send_ui(&mut self, src: &str, dest: &str, text: &[u8]) -> bool {
        let (s, d) = (c_string(src), c_string(dest));
        let n = text.len().min(MAX_INFO);
        // SAFETY: a function of the loaded DLL; the strings live across the call
        unsafe { (self.l2_send_ui)(s.as_ptr(), d.as_ptr(), 0xF0, 1, n as u16, text.as_ptr()) != 0 }
    }

    fn build_frame(&mut self, src: &str, path: &str, port: u8) -> (Box<Frame>, FramePath) {
        let (s, p) = (c_string(src), c_string(path));
        // SAFETY: all fields are integers or a raw pointer, zero is valid for each
        let mut f: Box<Frame> = Box::new(unsafe { std::mem::zeroed() });
        // SAFETY: a function of the loaded DLL; the frame and strings live across it
        unsafe {
            (self.build_frame)(&mut *f, s.as_ptr(), p.as_ptr());
        }
        f.channel = port;
        // SAFETY: the frame is valid
        let fp = unsafe { self.path_of(&*f) };
        (f, fp)
    }

    fn qso_of(&mut self, frame: &mut Box<Frame>) -> u16 {
        // SAFETY: a function of the loaded DLL
        unsafe { (self.l2_get_qnum)(&mut **frame) }
    }

    fn connect(&mut self, frame: &mut Box<Frame>) -> u16 {
        // SAFETY: a function of the loaded DLL
        unsafe { (self.l2_fconnect)(&mut **frame) }
    }

    fn set_monitor(&mut self, on: bool) {
        // SAFETY: functions of the loaded DLL; the DLL also reads the fields not set here
        unsafe {
            if on {
                let mut t = Trace {
                    ch_mask: 0xFFFF,
                    type_filter: 0,
                    trxfilter: 3,
                    call: [0; FLXCALL],
                    handle: 0,
                };
                (self.l2_set_monitor)(&mut t);
            } else if (self.l2_chk_monitor)() != 0 {
                (self.l2_clr_monitor)();
            }
        }
    }

    fn monitor_active(&mut self) -> bool {
        // SAFETY: a function of the loaded DLL
        unsafe { (self.l2_chk_monitor)() != 0 }
    }

    fn next_monitor(&mut self) -> Option<KernelMonitor> {
        // SAFETY: the kernel gives a frame or null; it stays valid until acknowledged
        unsafe {
            let p = (self.l2_get_monitor)();
            if p.is_null() {
                return None;
            }
            let f = ptr::read_unaligned(p);
            let n = (f.digis as usize).min(DIGIS);
            let digi = f.digi;
            let digis = digi[..n].iter().map(|d| self.call(d)).collect();
            let (text_ptr, text_len) = (f.text, f.textlen);
            let text = frame_text(text_ptr, text_len);
            let m = KernelMonitor {
                frame_type: f.frame_type,
                src: self.call(&f.source),
                dest: self.call(&f.dest),
                digis,
                next_digi: f.nextdigi,
                pid: f.pid,
                rx_seq: f.rx_seq,
                ns: f.ns,
                cmd: f.cmd != 0,
                pf: f.pf != 0,
                dama: f.dama != 0,
                tx: f.tx != 0,
                port: f.channel,
                text,
            };
            (self.l2_ack_monitor)();
            Some(m)
        }
    }

    fn exit(&mut self) {
        // SAFETY: a function of the loaded DLL
        unsafe {
            (self.ax_exit)();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts() {
        let ptr = std::mem::size_of::<*const u8>();
        assert_eq!(std::mem::size_of::<Frame>(), 32 + ptr + 4 + 56);
        assert_eq!(std::mem::size_of::<Info>(), 303);
        assert_eq!(std::mem::size_of::<Trace>(), 13);
    }

    /// An info block is as long as its text: nothing behind it is read.
    #[test]
    fn info_text_reads_len_bytes() {
        // header (len, pid) and five bytes of text, nothing more
        let block: Vec<u8> = [&5i16.to_le_bytes()[..], &[0xF0], b"hello"].concat();
        assert_eq!(block.len(), 8);
        // SAFETY: the block holds the header and the five bytes its length gives
        assert_eq!(unsafe { info_text(block.as_ptr().cast()) }, b"hello");

        let mut full = Info { len: -1, pid: 0xF0, text: [b'x'; MAXTEXT] };
        // SAFETY: a whole info block
        unsafe {
            assert!(info_text(&raw const full).is_empty());
            full.len = i16::MAX;
            assert_eq!(info_text(&raw const full).len(), MAXTEXT);
        }
    }

    #[test]
    fn monitor_text_is_limited() {
        let text = [b'x'; MAXTEXT];
        // SAFETY: MAXTEXT bytes, or null
        unsafe {
            assert_eq!(frame_text(text.as_ptr(), 3), b"xxx");
            assert_eq!(frame_text(text.as_ptr(), u16::MAX).len(), MAXTEXT);
            assert!(frame_text(text.as_ptr(), 0).is_empty());
            assert!(frame_text(ptr::null(), 7).is_empty());
        }
    }

    #[test]
    fn missing_dll_is_an_error() {
        // no FlexNet on the build machines; where it is installed, loading must work
        if candidates().iter().all(|p| !p.is_file()) {
            assert!(Dll::load().is_err());
        }
    }
}
