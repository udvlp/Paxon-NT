//! Linux kernel AX.25: an AX.25 interface of the Linux kernel (`ax0` of `kissattach`, `sp0` of
//! 6pack, `bpq0`, `scc0`, …) as a frame port. Paxon exchanges raw frames with the interface
//! through a packet socket (`AF_PACKET`); layer 2 stays Paxon's. So every radio driver of the
//! kernel serves Paxon, and other programs of the kernel (a node, a BBS, `ax25d`) use the same
//! radio at the same time.
//!
//! The socket takes every frame of the interface (`ETH_P_ALL`): the received ones go to layer 2
//! ([`DeviceEvent::Frame`]), the ones other programs send to the monitor only
//! ([`DeviceEvent::SentByOther`]). Paxon's own frames do not come back: the kernel gives a
//! packet socket no copy of what it sent itself.
//!
//! Every packet of an AX.25 interface starts with a KISS command byte, 0 for data, followed by
//! the frame without flags and FCS ([`encode`], [`decode`]). A frame longer than the interface
//! takes (its MTU) is dropped by the kernel; the device reports the longest information field
//! ([`max_info`], [`DeviceEvent::MaxInfo`]) and layer 2 sends no longer ones.
//!
//! The socket needs the right `CAP_NET_RAW` (`setcap cap_net_raw+ep paxon`, or root). The
//! calls of the interface and of the programs listening on it are the kernel's: Paxon must use
//! other calls, or both answer.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use crate::shutdown::{CloseLimits, Handle};
use crate::{Detail, Device, DeviceEvent, DeviceStatus, EventSink, KernelFault};

pub use crate::DEFAULT_AX25_PARAMS;

/// Where Linux lists the network interfaces.
pub const SYS_CLASS_NET: &str = "/sys/class/net";

/// `ARPHRD_AX25`: the hardware type of an AX.25 interface.
const ARPHRD_AX25: u32 = 3;

/// The longest information field of AX.25 (`ax25::MAX_INFO`).
const MAX_INFO: usize = 256;

/// The KISS command byte of a data frame.
const KISS_DATA: u8 = 0;

/// The command byte, two addresses and a control field.
const MIN_PACKET: usize = 16;

/// Settings of a Linux kernel AX.25 device (stored as `Interface`, `Parameters`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelParams {
    /// The name of the interface ("ax0").
    pub interface: String,
    /// Layer 2 parameters (see [`DEFAULT_AX25_PARAMS`]).
    pub ax25: String,
}

impl Default for KernelParams {
    fn default() -> Self {
        KernelParams { interface: "ax0".into(), ax25: DEFAULT_AX25_PARAMS.to_string() }
    }
}

impl KernelParams {
    /// Shown as the radio channel's name.
    pub fn radio_name(&self) -> String {
        format!("Kernel {}", self.interface.trim())
    }

    /// Stored (UI channel, connect history): the interface, which only one device can have.
    pub fn radio_id(&self) -> String {
        format!("kernel:{}", self.interface.trim())
    }

    /// Status text when ready.
    pub fn ready_text(&self) -> String {
        self.interface.trim().to_string()
    }

    /// The device has to be opened again for `new` (otherwise only the layer 2 parameters
    /// change).
    pub fn needs_restart(&self, new: &KernelParams) -> bool {
        self.interface.trim() != new.interface.trim()
    }
}

/// The packet for a frame (AX.25 without FCS): the KISS command byte of data and the frame.
pub fn encode(frame: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(frame.len() + 1);
    p.push(KISS_DATA);
    p.extend_from_slice(frame);
    p
}

/// Why a packet carries no frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discard {
    TooShort,
    /// A KISS command other than data (parameters for the TNC).
    NotData,
}

/// The frame in a packet of an AX.25 interface.
pub fn decode(packet: &[u8]) -> Result<&[u8], Discard> {
    if packet.len() < MIN_PACKET {
        return Err(Discard::TooShort);
    }
    if packet[0] != KISS_DATA {
        return Err(Discard::NotData);
    }
    Ok(&packet[1..])
}

/// The longest information field an interface of this MTU carries. The kernel takes packets
/// of MTU + 73 bytes (`AX25_MAX_HEADER_LEN`): the command byte, addresses with 8 digipeaters
/// (70), a control field of two bytes and the PID leave MTU − 1 for the information field.
pub fn max_info(mtu: usize) -> usize {
    mtu.saturating_sub(1).clamp(1, MAX_INFO)
}

/// An AX.25 interface of the kernel.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Interface {
    /// "ax0"
    pub name: String,
    /// Its call ("DB0XYZ-10"); `None` if it cannot be read.
    pub call: Option<String>,
    pub mtu: Option<usize>,
    pub up: bool,
}

/// The AX.25 interfaces in `dir` (the sysfs directory [`SYS_CLASS_NET`], or one built by a
/// test), sorted by name. None where there is no such directory (not Linux).
pub fn interfaces(dir: &Path) -> Vec<Interface> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> =
        entries.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect();
    names.sort();
    names.iter().filter_map(|n| interface(dir, n).ok()).collect()
}

/// The interface `name` in `dir`, if it is an AX.25 one.
pub fn interface(dir: &Path, name: &str) -> Result<Interface, KernelFault> {
    let name = name.trim();
    if name.is_empty() {
        return Err(KernelFault::NoInterface);
    }
    // a name with a slash or "..", typed into the settings, is no interface
    if name.contains('/') || name == "." || name == ".." {
        return Err(KernelFault::NotFound(name.to_string()));
    }
    let path = dir.join(name);
    let read = |file: &str| fs::read_to_string(path.join(file)).map(|s| s.trim().to_string());
    let Ok(kind) = read("type") else {
        return Err(KernelFault::NotFound(name.to_string()));
    };
    if kind.parse::<u32>().ok() != Some(ARPHRD_AX25) {
        return Err(KernelFault::NotAx25(name.to_string()));
    }
    let flags =
        read("flags").ok().and_then(|f| u32::from_str_radix(f.trim_start_matches("0x"), 16).ok());
    Ok(Interface {
        name: name.to_string(),
        call: read("address").ok().and_then(|a| call_of_address(&a)),
        mtu: read("mtu").ok().and_then(|m| m.parse().ok()),
        // IFF_UP
        up: flags.is_some_and(|f| f & 1 != 0),
    })
}

/// The call in the hardware address of an AX.25 interface as sysfs shows it
/// ("88:84:60:a0:b0:b4:74": seven bytes, the characters shifted left by one, the SSID in the
/// last one): "DB0XYZ-10".
pub fn call_of_address(address: &str) -> Option<String> {
    let bytes: Vec<u8> =
        address.split(':').map(|b| u8::from_str_radix(b, 16)).collect::<Result<_, _>>().ok()?;
    if bytes.len() != 7 {
        return None;
    }
    let call: String = bytes[..6].iter().map(|&b| (b >> 1) as char).collect();
    let call = call.trim_end();
    if call.is_empty() || !call.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) {
        return None;
    }
    let ssid = (bytes[6] >> 1) & 0x0F;
    Some(if ssid == 0 { call.to_string() } else { format!("{call}-{ssid}") })
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
enum Command {
    Send(Vec<Vec<u8>>),
    /// From the reader thread: the interface has gone or is down.
    Gone(KernelFault),
    /// From [`Device::close`]: the commands before it are done.
    Close,
}

/// A running Linux kernel AX.25 device.
pub struct KernelDevice(Handle<Command>);

impl KernelDevice {
    /// Starts the device thread. It reports `MaxInfo`, `Opened` and `Ready` once the packet
    /// socket is open on the interface. An interface that is not there or down (yet), or goes
    /// while the device runs, is looked for again every [`crate::REOPEN_INTERVAL`] (status
    /// `Error` with [`Detail::Reopening`] meanwhile). Without the right to raw sockets, on an
    /// interface that is no AX.25 one, or not on Linux: `Error` and `Closed`.
    pub fn open(params: KernelParams, events: EventSink) -> Self {
        Self::open_in(params, events, PathBuf::from(SYS_CLASS_NET), crate::REOPEN_INTERVAL)
    }

    /// As [`Self::open`] with another sysfs directory and pause before each new try.
    fn open_in(params: KernelParams, events: EventSink, dir: PathBuf, pause: Duration) -> Self {
        let (tx, rx) = mpsc::channel();
        let own_tx = tx.clone();
        let name = format!("kernel-{}", params.interface.trim());
        let thread = name.clone();
        KernelDevice(Handle::spawn_on(
            tx,
            rx,
            name,
            events,
            move |events, rx, _| {
                run(&params, &events, &rx, own_tx, &dir, pause);
                events.send(DeviceEvent::Closed);
            },
            |events, e| events.not_started(&thread, &e),
        ))
    }

    /// How long [`Device::close`] waits for the device thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.0.set_close_limits(limits);
    }
}

impl Device for KernelDevice {
    fn send(&self, frames: Vec<Vec<u8>>) -> bool {
        self.0.send(Command::Send(frames))
    }

    fn close(&mut self) {
        self.0.close_waking(Command::Close);
    }
}

impl Drop for KernelDevice {
    fn drop(&mut self) {
        self.close();
    }
}

/// Waits `pause` before the interface is looked for again; frames handed over meanwhile are
/// dropped (layer 2 repeats what matters). False when the device is closed.
fn wait_to_reopen(rx: &Receiver<Command>, pause: Duration) -> bool {
    let until = Instant::now() + pause;
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        match rx.recv_timeout(left) {
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => return false,
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// How a session on the open interface ended.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
enum Ended {
    Closed,
    Gone(KernelFault),
}

/// The device thread: opens the interface, serves it, opens it again after it has gone.
fn run(
    params: &KernelParams,
    events: &EventSink,
    rx: &Receiver<Command>,
    tx: Sender<Command>,
    dir: &Path,
    pause: Duration,
) {
    let mut fault: Option<KernelFault> = None;
    loop {
        if let Some(f) = fault.take() {
            events.status(DeviceStatus::Error, Detail::Reopening(Box::new(Detail::Kernel(f))));
            if !wait_to_reopen(rx, pause) {
                return;
            }
        }
        events.status(DeviceStatus::Init, Detail::Text(params.ready_text()));
        let opened = interface(dir, &params.interface).and_then(|i| {
            if i.up {
                sys::Socket::open(&i.name).map(|s| (s, i))
            } else {
                Err(KernelFault::Down(i.name))
            }
        });
        let (socket, iface) = match opened {
            Ok(o) => o,
            Err(f) if f.retry() => {
                events.send(DeviceEvent::Debug(format!("{}: {f}", params.interface.trim())));
                fault = Some(f);
                continue;
            }
            Err(f) => {
                events.status(DeviceStatus::Error, Detail::Kernel(f));
                return;
            }
        };
        if let Some(mtu) = iface.mtu {
            events.send(DeviceEvent::MaxInfo(max_info(mtu)));
        }
        events.send(DeviceEvent::Opened {
            radio_name: params.radio_name(),
            radio_id: params.radio_id(),
        });
        events.status(DeviceStatus::Ready, Detail::Text(params.ready_text()));
        match sys::serve(socket, &iface.name, events, rx, tx.clone()) {
            Ended::Closed => return,
            Ended::Gone(f) => fault = Some(f),
        }
    }
}

#[cfg(target_os = "linux")]
mod sys {
    //! The packet socket. `unsafe` only around the calls of the C library.

    use std::ffi::CString;
    use std::io;
    use std::mem;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, Sender};
    use std::thread;
    use std::time::Duration;

    use super::{Command, Ended, decode, encode};
    use crate::{DeviceEvent, EventSink, KernelFault};

    /// How often the reader thread looks whether it shall end.
    const READ_TIMEOUT: Duration = Duration::from_millis(200);

    /// A packet socket bound to one interface, for all protocols (`ETH_P_ALL`).
    pub(super) struct Socket {
        fd: OwnedFd,
        ifindex: i32,
    }

    /// An address of the interface for `protocol` (`ETH_P_*`).
    fn address(ifindex: i32, protocol: i32) -> libc::sockaddr_ll {
        // SAFETY: sockaddr_ll is plain data; all zero is a valid value
        let mut a: libc::sockaddr_ll = unsafe { mem::zeroed() };
        a.sll_family = libc::AF_PACKET as u16;
        a.sll_protocol = (protocol as u16).to_be();
        a.sll_ifindex = ifindex;
        a
    }

    /// What a failed call means for the interface.
    fn fault(e: &io::Error, interface: &str) -> KernelFault {
        match e.raw_os_error() {
            Some(libc::EPERM | libc::EACCES) => {
                let exe = std::env::current_exe()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| "paxon".into());
                KernelFault::NoPermission(exe)
            }
            Some(libc::ENODEV | libc::ENXIO) => KernelFault::NotFound(interface.to_string()),
            Some(libc::ENETDOWN) => KernelFault::Down(interface.to_string()),
            _ => KernelFault::Other(format!("{interface}: {e}")),
        }
    }

    impl Socket {
        pub(super) fn open(interface: &str) -> Result<Socket, KernelFault> {
            let name = CString::new(interface)
                .map_err(|_| KernelFault::NotFound(interface.to_string()))?;
            // SAFETY: a valid C string
            let ifindex = unsafe { libc::if_nametoindex(name.as_ptr()) } as i32;
            if ifindex == 0 {
                return Err(fault(&io::Error::last_os_error(), interface));
            }
            // SAFETY: no pointers; the descriptor is owned at once
            let fd = unsafe {
                libc::socket(
                    libc::AF_PACKET,
                    libc::SOCK_RAW | libc::SOCK_CLOEXEC,
                    i32::from((libc::ETH_P_ALL as u16).to_be()),
                )
            };
            if fd < 0 {
                return Err(fault(&io::Error::last_os_error(), interface));
            }
            // SAFETY: a new descriptor nobody else owns
            let fd = unsafe { OwnedFd::from_raw_fd(fd) };
            let a = address(ifindex, libc::ETH_P_ALL);
            // SAFETY: the address and its size belong together
            let r = unsafe {
                libc::bind(
                    fd.as_raw_fd(),
                    (&a as *const libc::sockaddr_ll).cast(),
                    mem::size_of::<libc::sockaddr_ll>() as libc::socklen_t,
                )
            };
            if r < 0 {
                return Err(fault(&io::Error::last_os_error(), interface));
            }
            let timeout =
                libc::timeval { tv_sec: 0, tv_usec: READ_TIMEOUT.as_micros() as libc::suseconds_t };
            // SAFETY: the option and its size belong together
            let r = unsafe {
                libc::setsockopt(
                    fd.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_RCVTIMEO,
                    (&timeout as *const libc::timeval).cast(),
                    mem::size_of::<libc::timeval>() as libc::socklen_t,
                )
            };
            if r < 0 {
                return Err(fault(&io::Error::last_os_error(), interface));
            }
            Ok(Socket { fd, ifindex })
        }

        /// Sends a packet to the interface.
        fn send(&self, packet: &[u8]) -> io::Result<()> {
            let a = address(self.ifindex, libc::ETH_P_AX25);
            // SAFETY: buffer and address with their sizes
            let n = unsafe {
                libc::sendto(
                    self.fd.as_raw_fd(),
                    packet.as_ptr().cast(),
                    packet.len(),
                    0,
                    (&a as *const libc::sockaddr_ll).cast(),
                    mem::size_of::<libc::sockaddr_ll>() as libc::socklen_t,
                )
            };
            if n < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
        }

        /// Receives a packet: its length, and whether it was sent (by another program) or
        /// received; `None` for a packet of another interface or protocol.
        fn recv(&self, buf: &mut [u8]) -> io::Result<Option<(usize, bool)>> {
            // SAFETY: sockaddr_ll is plain data
            let mut a: libc::sockaddr_ll = unsafe { mem::zeroed() };
            let mut len = mem::size_of::<libc::sockaddr_ll>() as libc::socklen_t;
            // SAFETY: buffer and address with their sizes
            let n = unsafe {
                libc::recvfrom(
                    self.fd.as_raw_fd(),
                    buf.as_mut_ptr().cast(),
                    buf.len(),
                    0,
                    (&mut a as *mut libc::sockaddr_ll).cast(),
                    &mut len,
                )
            };
            if n < 0 {
                return Err(io::Error::last_os_error());
            }
            if a.sll_ifindex != self.ifindex
                || u16::from_be(a.sll_protocol) != libc::ETH_P_AX25 as u16
            {
                return Ok(None);
            }
            Ok(Some((n as usize, a.sll_pkttype == libc::PACKET_OUTGOING)))
        }
    }

    /// Serves the open interface until the device is closed or the interface goes.
    pub(super) fn serve(
        socket: Socket,
        interface: &str,
        events: &EventSink,
        rx: &Receiver<Command>,
        tx: Sender<Command>,
    ) -> Ended {
        let socket = Arc::new(socket);
        let stop = Arc::new(AtomicBool::new(false));
        let reader = {
            let (socket, stop, events) = (Arc::clone(&socket), Arc::clone(&stop), events.clone());
            let interface = interface.to_string();
            thread::Builder::new()
                .name(format!("kernel-rx-{interface}"))
                .spawn(move || read_loop(&socket, &interface, &stop, &events, &tx))
        };
        let reader = match reader {
            Ok(r) => r,
            Err(e) => return Ended::Gone(KernelFault::Other(e.to_string())),
        };
        let ended = loop {
            match rx.recv() {
                Ok(Command::Send(frames)) => {
                    if let Some(f) = send(&socket, interface, &frames, events) {
                        break Ended::Gone(f);
                    }
                }
                Ok(Command::Gone(f)) => break Ended::Gone(f),
                Ok(Command::Close) | Err(_) => break Ended::Closed,
            }
        };
        stop.store(true, Ordering::Relaxed);
        let _ = reader.join();
        ended
    }

    /// Sends frames; a fault when the interface has gone.
    fn send(
        socket: &Socket,
        interface: &str,
        frames: &[Vec<u8>],
        events: &EventSink,
    ) -> Option<KernelFault> {
        for f in frames.iter().filter(|f| !f.is_empty()) {
            let Err(e) = socket.send(&encode(f)) else { continue };
            match e.raw_os_error() {
                Some(libc::ENETDOWN | libc::ENODEV | libc::ENXIO) => {
                    return Some(fault(&e, interface));
                }
                // the queue of the interface is full: layer 2 repeats what matters
                Some(libc::ENOBUFS | libc::EAGAIN) => {}
                _ => {
                    let n = f.len();
                    events.send(DeviceEvent::Debug(format!(
                        "{interface}: Rahmen ({n} Bytes) nicht gesendet: {e}"
                    )));
                }
            }
        }
        None
    }

    /// The reader thread: packets to frames.
    fn read_loop(
        socket: &Socket,
        interface: &str,
        stop: &AtomicBool,
        events: &EventSink,
        tx: &Sender<Command>,
    ) {
        let mut buf = vec![0u8; 4096];
        while !stop.load(Ordering::Relaxed) {
            let (n, sent) = match socket.recv(&mut buf) {
                Ok(Some(p)) => p,
                Ok(None) => continue,
                Err(e) => match e.raw_os_error() {
                    Some(libc::EAGAIN | libc::EINTR) => continue,
                    Some(libc::ENETDOWN | libc::ENODEV | libc::ENXIO) => {
                        let _ = tx.send(Command::Gone(fault(&e, interface)));
                        return;
                    }
                    _ => {
                        thread::sleep(Duration::from_millis(50));
                        continue;
                    }
                },
            };
            let Ok(frame) = decode(&buf[..n]) else { continue };
            let event = if sent {
                DeviceEvent::SentByOther(frame.to_vec())
            } else {
                DeviceEvent::Frame(frame.to_vec())
            };
            if !events.send(event) {
                return;
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod sys {
    //! Not Linux: there are no AX.25 interfaces.

    use std::sync::mpsc::{Receiver, Sender};

    use super::{Command, Ended};
    use crate::{EventSink, KernelFault};

    pub(super) enum Socket {}

    impl Socket {
        pub(super) fn open(_interface: &str) -> Result<Socket, KernelFault> {
            Err(KernelFault::NotLinux)
        }
    }

    pub(super) fn serve(
        socket: Socket,
        _interface: &str,
        _events: &EventSink,
        _rx: &Receiver<Command>,
        _tx: Sender<Command>,
    ) -> Ended {
        match socket {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_and_frames() {
        let frame: Vec<u8> = (1..=20).collect();
        let p = encode(&frame);
        assert_eq!(p[0], 0);
        assert_eq!(decode(&p), Ok(&frame[..]));
        assert_eq!(decode(&p[..10]), Err(Discard::TooShort));
        let mut q = p.clone();
        q[0] = 0x06;
        assert_eq!(decode(&q), Err(Discard::NotData));
    }

    #[test]
    fn longest_information_field() {
        assert_eq!(max_info(256), 255);
        assert_eq!(max_info(1500), 256);
        assert_eq!(max_info(0), 1);
        assert_eq!(max_info(236), 235);
    }

    #[test]
    fn calls_of_addresses() {
        // DB0XYZ-10: D=0x44, B=0x42, 0=0x30, X=0x58, Y=0x59, Z=0x5A, SSID 10
        assert_eq!(call_of_address("88:84:60:b0:b2:b4:74").as_deref(), Some("DB0XYZ-10"));
        // DG1FA with a blank, SSID 0
        assert_eq!(call_of_address("88:8e:62:8c:82:40:60").as_deref(), Some("DG1FA"));
        assert_eq!(call_of_address("88:84:60"), None);
        assert_eq!(call_of_address("00:00:00:00:00:00:00"), None);
        assert_eq!(call_of_address("zz:84:60:b0:b2:b4:74"), None);
    }

    /// A sysfs tree as a test builds it.
    fn sysfs(entries: &[(&str, &str, &str, &str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "paxon-sysfs-{}-{}",
            std::process::id(),
            entries.iter().map(|e| e.0).collect::<Vec<_>>().join("-")
        ));
        let _ = fs::remove_dir_all(&dir);
        for (name, kind, address, mtu, flags) in entries {
            let d = dir.join(name);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("type"), format!("{kind}\n")).unwrap();
            fs::write(d.join("address"), format!("{address}\n")).unwrap();
            fs::write(d.join("mtu"), format!("{mtu}\n")).unwrap();
            fs::write(d.join("flags"), format!("{flags}\n")).unwrap();
        }
        dir
    }

    #[test]
    fn interfaces_of_sysfs() {
        let dir = sysfs(&[
            ("eth0", "1", "00:11:22:33:44:55", "1500", "0x1003"),
            ("ax1", "3", "88:8e:62:8c:82:40:60", "236", "0x1002"),
            ("ax0", "3", "88:84:60:b0:b2:b4:74", "256", "0x1043"),
        ]);
        let found = interfaces(&dir);
        assert_eq!(
            found,
            [
                Interface {
                    name: "ax0".into(),
                    call: Some("DB0XYZ-10".into()),
                    mtu: Some(256),
                    up: true
                },
                Interface {
                    name: "ax1".into(),
                    call: Some("DG1FA".into()),
                    mtu: Some(236),
                    up: false
                },
            ]
        );
        assert_eq!(interface(&dir, "eth0"), Err(KernelFault::NotAx25("eth0".into())));
        assert_eq!(interface(&dir, "ax9"), Err(KernelFault::NotFound("ax9".into())));
        assert_eq!(interface(&dir, " "), Err(KernelFault::NoInterface));
        assert_eq!(interface(&dir, "../ax0"), Err(KernelFault::NotFound("../ax0".into())));
        assert!(interfaces(&dir.join("none")).is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn names_of_the_port() {
        let p = KernelParams { interface: " ax0 ".into(), ..KernelParams::default() };
        assert_eq!(p.radio_name(), "Kernel ax0");
        assert_eq!(p.radio_id(), "kernel:ax0");
        assert_eq!(p.ready_text(), "ax0");
        assert!(!p.needs_restart(&KernelParams::default()));
        assert!(p.needs_restart(&KernelParams { interface: "sp0".into(), ..p.clone() }));
        assert!(KernelFault::NotFound("ax0".into()).retry());
        assert!(!KernelFault::NoPermission("paxon".into()).retry());
    }

    /// An interface that is not there is looked for again; one that is no AX.25 interface ends
    /// the device. (Not Linux: the device ends with "Linux only" once the interface is found.)
    #[test]
    fn missing_and_wrong_interfaces() {
        let dir = sysfs(&[("eth9", "1", "00:11:22:33:44:55", "1500", "0x1003")]);
        let (tx, rx) = mpsc::channel();
        let p = KernelParams { interface: "ax7".into(), ..KernelParams::default() };
        let mut d =
            KernelDevice::open_in(p, EventSink::new(1, tx), dir.clone(), Duration::from_millis(20));
        let reopening = |m: crate::DeviceMessage| {
            matches!(
                m.event,
                DeviceEvent::Status { status: DeviceStatus::Error, detail: Detail::Reopening(_) }
            )
        };
        let mut seen = 0;
        while seen < 2 {
            if reopening(rx.recv_timeout(Duration::from_secs(5)).unwrap()) {
                seen += 1;
            }
        }
        d.close();
        assert!(rx.iter().any(|m| m.event == DeviceEvent::Closed));

        let (tx, rx) = mpsc::channel();
        let p = KernelParams { interface: "eth9".into(), ..KernelParams::default() };
        let _d =
            KernelDevice::open_in(p, EventSink::new(1, tx), dir.clone(), Duration::from_millis(20));
        let events: Vec<DeviceEvent> = rx.iter().map(|m| m.event).collect();
        assert!(events.contains(&DeviceEvent::Status {
            status: DeviceStatus::Error,
            detail: Detail::Kernel(KernelFault::NotAx25("eth9".into()))
        }));
        assert_eq!(events.last(), Some(&DeviceEvent::Closed));
        fs::remove_dir_all(&dir).unwrap();
    }
}
