//! What a device says about its state, as data: the program puts it into words in the
//! language set ([`Detail`]); the English text of [`fmt::Display`] is for logs and tests.

use std::fmt;

use flexnet_api::proto::fault::{self, Fault};

/// State of a device, as the device list shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeviceStatus {
    Ready,
    Init,
    Error,
    Inactive,
}

/// The detail shown after the state of a device ("Ready - host:10093").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Detail {
    /// Nothing besides the state.
    #[default]
    None,
    /// Shown as it is: names and numbers ("COM3, 9600", "host:10093"), texts of a TNC.
    Text(String),
    /// AXUDP: the local UDP port, the other station not yet known.
    UdpPort(u16),
    /// AXUDP: the local UDP port cannot be used.
    UdpPortFailed { port: u16, error: String },
    /// AXUDP: no other station is set.
    NoRemote,
    /// AXUDP: the address of the other station is empty.
    NoAddress,
    /// AXUDP: the name of the other station has no (IPv4) address.
    HostNotFound(String),
    /// AXUDP, ready: datagrams of the other station dropped so far because their
    /// FCS is wrong (its program sends none, or something else than AXUDP).
    BadFcs(u32),
    /// A serial TNC: no port is set.
    NoPort,
    /// Hostmode: the port is being opened, or could not be.
    OpeningPort,
    /// The port could not be opened (port, the error of the system).
    OpenFailed { port: String, error: String },
    /// Another device has the serial port open with other line settings ("9600",
    /// "9600, RTS/CTS").
    PortShared { port: String, settings: String },
    /// The soundmodem: the program was built without sound.
    NoSound,
    /// The soundmodem: there is no sound device of this name (empty: no default device).
    SoundNotFound(String),
    /// The byte stream to the TNC has failed.
    Stream(StreamFault),
    /// 6PACK: the TNC on `port` does not answer.
    TncNoAnswer { port: String },
    /// Hostmode: a resync step.
    Resync(ResyncStep),
    /// Hostmode: the TNC is in hostmode, the init commands go out.
    SendingInit,
    /// Hostmode, ready again: the resyncs so far.
    ErrorCount(u32),
    /// A serial device (hostmode, KISS, 6PACK): the port has gone, takes nothing or cannot be
    /// opened (the cause) and is opened again shortly.
    Reopening(Box<Detail>),
    /// FlexNet: a step of the start.
    FlexStart(FlexStart),
    /// FlexNet: the kernel is not there or has failed.
    Flex(FlexFault),
    /// Linux kernel AX.25: the interface cannot be used.
    Kernel(KernelFault),
}

/// Why a Linux kernel AX.25 interface cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KernelFault {
    /// The device exists on Linux only.
    NotLinux,
    /// No interface is set.
    NoInterface,
    /// There is no interface of this name (`kissattach` has not run yet, or has ended).
    NotFound(String),
    /// The interface is no AX.25 interface.
    NotAx25(String),
    /// The interface is down.
    Down(String),
    /// Raw sockets need the right `CAP_NET_RAW` (the program's path).
    NoPermission(String),
    /// Another failure of the system, as text.
    Other(String),
}

impl KernelFault {
    /// The interface may come (back): the device tries again.
    pub fn retry(&self) -> bool {
        matches!(self, KernelFault::NotFound(_) | KernelFault::Down(_) | KernelFault::Other(_))
    }
}

impl fmt::Display for KernelFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KernelFault::NotLinux => f.write_str("Kernel-AX.25 exists on Linux only"),
            KernelFault::NoInterface => f.write_str("no interface set"),
            KernelFault::NotFound(i) => write!(f, "interface {i} not found"),
            KernelFault::NotAx25(i) => write!(f, "{i} is no AX.25 interface"),
            KernelFault::Down(i) => write!(f, "interface {i} is down"),
            KernelFault::NoPermission(exe) => {
                write!(f, "no permission for raw sockets (setcap cap_net_raw+ep {exe})")
            }
            KernelFault::Other(e) => f.write_str(e),
        }
    }
}

/// How the byte stream to a TNC failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamFault {
    /// Bytes could not be written in time.
    WriteTimeout,
    Write(String),
    /// The other end has closed the stream.
    Closed,
    Read(String),
    /// An AGWPE server is of no use to the device.
    Agwpe(AgwpeFault),
}

/// Why the connection to an AGWPE server is given up (and tried again).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgwpeFault {
    /// The server does not answer: it has gone, or it has not let Paxon in (it says nothing
    /// about a missing or wrong login).
    NoAnswer,
    /// The server has no radio port of this number (1 for the first).
    NoRadioPort(u32),
    /// What the server sends is not the AGWPE interface (a wrong TCP port).
    OutOfStep,
}

impl fmt::Display for AgwpeFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgwpeFault::NoAnswer => f.write_str("no answer (check user and password)"),
            AgwpeFault::NoRadioPort(n) => write!(f, "the server has no radio port {n}"),
            AgwpeFault::OutOfStep => f.write_str("no AGWPE server"),
        }
    }
}

/// The steps of a hostmode resync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResyncStep {
    Start,
    /// Single bytes are sent; the number of the byte.
    Byte(u32),
    /// The TNC has answered.
    Receiving,
    SwitchingToHostmode,
}

/// The steps of a FlexNet start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexStart {
    LoadingDll,
    /// `ax_init`
    KernelInit,
    StartingHelper,
    /// The helper again, with administrator rights (UAC prompt).
    StartingHelperElevated,
}

/// Why there is no FlexNet kernel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlexFault {
    /// The paths tried with the system's reasons ("" if not given).
    DllNotFound(String),
    /// The DLL is a 32-bit one (its name).
    Dll32Bit(String),
    /// The DLL failed to initialise, for want of administrator rights (its name).
    DllInitFailed(String),
    /// Functions the DLL lacks.
    MissingFunctions(Vec<String>),
    /// `ax_init` did not start the kernel.
    NotLoaded,
    /// FlexNet exists on Windows only.
    Unavailable,
    /// The helper program is missing (its path).
    HelperNotFound(String),
    /// The helper program cannot be started.
    HelperStart(String),
    /// The user declined the administrator rights for the helper (UAC).
    HelperDeclined,
    /// The helper speaks another protocol version.
    HelperVersion(u32),
    /// The helper has crashed: its exit code as shown ("0xC0000005", "3").
    HelperCrashed(String),
    /// The helper has ended without an exit code (killed by a signal): how, as the system
    /// words it ("signal: 9 (SIGKILL)").
    HelperKilled(String),
    /// The helper does not answer.
    HelperNoAnswer,
    /// The helper answered with a message of the wrong kind (the message, as text).
    HelperUnexpected(String),
    /// A message of the helper, or a request as the helper read it, cannot be decoded.
    HelperInvalid(String),
    /// The helper has got the handshake twice.
    HelperHelloTwice,
    /// The helper's handshake reason: it speaks protocol version `helper`, Paxon `paxon`.
    HelperProtocol { helper: u32, paxon: u32 },
    /// The helper's handshake reason: the first request was no handshake (the request).
    HelperNoHello(String),
    /// The helper's handshake reason: the handshake cannot be decoded.
    InvalidHello(String),
    /// The helper broke the protocol (what it did, as text).
    Helper(String),
    /// Another failure, as text (of the system or the helper).
    Other(String),
}

impl FlexFault {
    /// The reason a helper gives for having no kernel: a code of `KernelError::code`, or a
    /// text.
    pub fn from_code(code: &str) -> FlexFault {
        match code {
            "dll-not-found" => FlexFault::DllNotFound(String::new()),
            "dll-32bit" => FlexFault::Dll32Bit(flexnet_api::DLL_NAME.to_string()),
            "dll-init" => FlexFault::DllInitFailed(flexnet_api::DLL_NAME.to_string()),
            "not-loaded" => FlexFault::NotLoaded,
            "unavailable" => FlexFault::Unavailable,
            _ if code.starts_with("dll-not-found:") => {
                FlexFault::DllNotFound(code["dll-not-found:".len()..].to_string())
            }
            _ => match code.strip_prefix("missing:") {
                Some(names) => {
                    FlexFault::MissingFunctions(names.split('/').map(str::to_string).collect())
                }
                None => match fault::parse(code) {
                    Some(Fault::Version { helper, paxon }) => {
                        FlexFault::HelperProtocol { helper, paxon }
                    }
                    Some(Fault::NoHello(r)) => FlexFault::HelperNoHello(r),
                    Some(Fault::Invalid(e)) => FlexFault::InvalidHello(e),
                    Some(Fault::HelloTwice) => FlexFault::HelperHelloTwice,
                    None => FlexFault::Other(code.to_string()),
                },
            },
        }
    }
}

impl FlexFault {
    /// The error message of the helper ([`flexnet_api::proto::Response::Error`]).
    pub fn from_refusal(message: &str) -> FlexFault {
        match fault::parse(message) {
            Some(Fault::Invalid(e)) => FlexFault::HelperInvalid(e),
            Some(Fault::HelloTwice) => FlexFault::HelperHelloTwice,
            _ => FlexFault::Helper(message.to_string()),
        }
    }
}

impl From<&flexnet_api::KernelError> for FlexFault {
    fn from(e: &flexnet_api::KernelError) -> FlexFault {
        FlexFault::from_code(&e.code())
    }
}

impl fmt::Display for StreamFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StreamFault::WriteTimeout => f.write_str("write: timeout"),
            StreamFault::Write(e) => write!(f, "write: {e}"),
            StreamFault::Closed => f.write_str("read: connection closed"),
            StreamFault::Read(e) => write!(f, "read: {e}"),
            StreamFault::Agwpe(e) => e.fmt(f),
        }
    }
}

impl fmt::Display for FlexFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const HELPER: &str = "FlexNet helper";
        match self {
            FlexFault::DllNotFound(tried) if tried.is_empty() => f.write_str("DLL not found"),
            FlexFault::DllNotFound(tried) => write!(f, "DLL not found: {tried}"),
            FlexFault::Dll32Bit(dll) => {
                write!(f, "{dll} is a 32-bit DLL; a 64-bit program cannot load it")
            }
            FlexFault::DllInitFailed(dll) => {
                write!(f, "{dll} failed to initialise (administrator rights needed)")
            }
            FlexFault::MissingFunctions(names) => {
                write!(f, "not in the DLL: {}", names.join(" / "))
            }
            FlexFault::NotLoaded => f.write_str("kernel not loaded"),
            FlexFault::Unavailable => f.write_str("FlexNet is available on Windows only"),
            FlexFault::HelperNotFound(exe) => write!(f, "{HELPER} not found: {exe}"),
            FlexFault::HelperStart(e) => write!(f, "{HELPER} cannot be started: {e}"),
            FlexFault::HelperDeclined => {
                write!(f, "{HELPER}: administrator rights declined; FlexNet needs them")
            }
            FlexFault::HelperVersion(v) => {
                let own = flexnet_api::proto::PROTOCOL_VERSION;
                write!(f, "{HELPER} does not match Paxon (protocol {v} instead of {own})")
            }
            FlexFault::HelperCrashed(code) => write!(f, "{HELPER} crashed (exit code {code})"),
            FlexFault::HelperKilled(how) => write!(f, "{HELPER} crashed ({how})"),
            FlexFault::HelperNoAnswer => write!(f, "{HELPER} does not answer"),
            FlexFault::HelperUnexpected(r) => write!(f, "{HELPER}: unexpected answer {r}"),
            FlexFault::HelperInvalid(e) => write!(f, "{HELPER}: invalid message: {e}"),
            FlexFault::HelperHelloTwice => write!(f, "{HELPER}: Hello twice"),
            FlexFault::HelperProtocol { helper, paxon } => {
                write!(f, "paxon-flexnet: protocol version {helper}, Paxon expects {paxon}")
            }
            FlexFault::HelperNoHello(r) => write!(f, "paxon-flexnet: Hello expected, not {r}"),
            FlexFault::InvalidHello(e) => write!(f, "invalid message: {e}"),
            FlexFault::Helper(t) => write!(f, "{HELPER}: {t}"),
            FlexFault::Other(t) => f.write_str(t),
        }
    }
}

impl fmt::Display for Detail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Detail::None => Ok(()),
            Detail::Text(t) => f.write_str(t),
            Detail::UdpPort(p) => write!(f, "UDP port {p}"),
            Detail::UdpPortFailed { port, error } => write!(f, "UDP port {port}: {error}"),
            Detail::NoRemote => f.write_str("no remote station set"),
            Detail::NoAddress => f.write_str("no address given"),
            Detail::HostNotFound(h) => write!(f, "address {h} not found"),
            Detail::BadFcs(n) => write!(f, "datagrams dropped for a wrong FCS: {n}"),
            Detail::NoPort => f.write_str("no port set"),
            Detail::OpeningPort => f.write_str("opening the port"),
            Detail::OpenFailed { port, error } => write!(f, "{port}: {error}"),
            Detail::PortShared { port, settings } => {
                write!(f, "{port}: in use by another device with other settings ({settings})")
            }
            Detail::NoSound => f.write_str("the program was built without sound"),
            Detail::SoundNotFound(d) if d.is_empty() => f.write_str("no default sound device"),
            Detail::SoundNotFound(d) => write!(f, "sound device {d} not found"),
            Detail::Stream(s) => s.fmt(f),
            Detail::TncNoAnswer { port } => write!(f, "{port} - TNC does not answer"),
            Detail::Resync(s) => match s {
                ResyncStep::Start => f.write_str("Resync: start"),
                ResyncStep::Byte(n) => write!(f, "Resync: {n}"),
                ResyncStep::Receiving => f.write_str("Resync: receiving"),
                ResyncStep::SwitchingToHostmode => f.write_str("Resync: switching to hostmode"),
            },
            Detail::SendingInit => f.write_str("in hostmode, sending init"),
            Detail::ErrorCount(n) => write!(f, "{n} errors"),
            Detail::Reopening(cause) => write!(f, "{cause} - opening the port again"),
            Detail::FlexStart(s) => f.write_str(match s {
                FlexStart::LoadingDll => "loading the DLL...",
                FlexStart::KernelInit => "ax_init...",
                FlexStart::StartingHelper => "starting paxon-flexnet...",
                FlexStart::StartingHelperElevated => {
                    "starting paxon-flexnet with administrator rights..."
                }
            }),
            Detail::Flex(e) => e.fmt(f),
            Detail::Kernel(e) => e.fmt(f),
        }
    }
}
