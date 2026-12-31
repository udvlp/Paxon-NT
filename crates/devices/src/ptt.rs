//! Keying the transmitter for the soundmodem: none (VOX of the transceiver or of the
//! interface), the RTS or DTR line of a serial port, a GPIO pin of a USB sound chip of
//! C-Media's CM108 family (CM108, CM119; interfaces such as the Digirig and the AIOC), or the
//! CI-V interface of an Icom transceiver ([`crate::civ`]).
//!
//! The CM108 takes the pins in a HID output report: a reserved byte, the levels of the pins,
//! the pins that are outputs, a reserved byte (GPIO1 is bit 0).
//!
//! Several modems can key over one interface: it is opened once.

use std::io;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::OpenError;
use crate::civ::{Civ, CivParams};
#[cfg(target_family = "wasm")]
use crate::no_hid as hidapi;

/// How the transmitter is keyed, as the settings store it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PttKind {
    /// Not at all: the transceiver or the interface keys on the audio (VOX).
    #[default]
    None,
    /// The RTS line of a serial port.
    Rts,
    /// The DTR line of a serial port.
    Dtr,
    /// A GPIO pin of a CM108 sound chip.
    Cm108,
    /// A command to an Icom transceiver over CI-V.
    Civ,
}

impl PttKind {
    pub const ALL: [PttKind; 5] =
        [PttKind::None, PttKind::Rts, PttKind::Dtr, PttKind::Cm108, PttKind::Civ];

    /// The name stored in the settings.
    pub fn name(self) -> &'static str {
        match self {
            PttKind::None => "none",
            PttKind::Rts => "rts",
            PttKind::Dtr => "dtr",
            PttKind::Cm108 => "cm108",
            PttKind::Civ => "civ",
        }
    }

    /// The kind of a stored name; none for one that is unknown.
    pub fn of_name(name: &str) -> PttKind {
        PttKind::ALL.into_iter().find(|k| k.name() == name).unwrap_or_default()
    }
}

/// The settings of the PTT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PttParams {
    pub kind: PttKind,
    /// The serial port (RTS, DTR, CI-V) or the CM108 device ([`list_cm108`]; empty: the first one
    /// found).
    pub port: String,
    /// The GPIO pin of the CM108, 1..8 (interfaces mostly use 3).
    pub gpio: u8,
    /// The addresses and the speed of CI-V.
    pub civ: CivParams,
}

impl Default for PttParams {
    fn default() -> Self {
        PttParams {
            kind: PttKind::None,
            port: String::new(),
            gpio: DEFAULT_GPIO,
            civ: CivParams::default(),
        }
    }
}

/// The pin most interfaces with a CM108 key the transmitter with.
pub const DEFAULT_GPIO: u8 = 3;

/// The USB vendors and products of sound chips that key through CM108 GPIO: C-Media (any
/// product) and the AIOC, which takes the same reports.
const CM108_DEVICES: [(u16, Option<u16>); 2] = [(0x0D8C, None), (0x1209, Some(0x7388))];

/// The output report that sets pin `gpio` (1..8) to `on`.
pub fn cm108_report(gpio: u8, on: bool) -> [u8; 5] {
    let pin = 1u8 << (gpio.clamp(1, 8) - 1);
    // report ID 0 in front: the chip has unnumbered reports
    [0, 0, if on { pin } else { 0 }, pin, 0]
}

/// The CM108 chips on the USB, by name ("C-Media USB Audio Device"; the second of a name
/// "... (2)").
pub fn list_cm108() -> Vec<String> {
    let Ok(api) = hidapi::HidApi::new() else { return Vec::new() };
    cm108_devices(&api).into_iter().map(|(name, _)| name).collect()
}

fn cm108_devices(api: &hidapi::HidApi) -> Vec<(String, std::ffi::CString)> {
    let mut found: Vec<(String, std::ffi::CString)> = Vec::new();
    for d in api.device_list() {
        let fits = CM108_DEVICES
            .iter()
            .any(|&(v, p)| d.vendor_id() == v && p.is_none_or(|p| p == d.product_id()));
        // one chip can have several HID interfaces: one entry per path
        if !fits || found.iter().any(|(_, p)| p.as_c_str() == d.path()) {
            continue;
        }
        let base = d
            .product_string()
            .filter(|s| !s.trim().is_empty())
            .map_or_else(|| format!("CM108 {:04X}", d.product_id()), |s| s.trim().to_string());
        let n = found.iter().filter(|(name, _)| name.starts_with(&base)).count();
        let name = if n == 0 { base } else { format!("{base} ({})", n + 1) };
        found.push((name, d.path().to_owned()));
    }
    found
}

/// What keys: an open serial port, chip or CI-V interface.
enum Hardware {
    Serial(Box<dyn serialport::SerialPort>),
    Cm108(hidapi::HidDevice),
    Civ(Civ),
    /// Tests: takes the lines and how they are set.
    #[cfg(test)]
    Fake(std::sync::mpsc::Sender<(u8, bool)>),
}

/// The lines of a serial port (of a CM108 the pins 1..8, of CI-V 0).
const RTS: u8 = 0;
const DTR: u8 = 1;

impl Hardware {
    fn set(&mut self, line: u8, on: bool) -> io::Result<()> {
        match self {
            Hardware::Serial(port) if line == RTS => {
                port.write_request_to_send(on).map_err(io::Error::from)
            }
            Hardware::Serial(port) => port.write_data_terminal_ready(on).map_err(io::Error::from),
            Hardware::Cm108(device) => device
                .write(&cm108_report(line, on))
                .map(|_| ())
                .map_err(|e| io::Error::new(io::ErrorKind::NotConnected, e.to_string())),
            Hardware::Civ(civ) => civ.set(on),
            #[cfg(test)]
            Hardware::Fake(tx) => tx.send((line, on)).map_err(|_| io::ErrorKind::BrokenPipe.into()),
        }
    }
}

/// An open interface with the PTTs that use it: two modems on one transceiver key the same
/// line, two transceivers can hang on the RTS and DTR lines of one serial port or on two pins
/// of a chip.
struct Interface {
    /// The kind and the port, which are opened once.
    name: String,
    /// What it was opened with, for the message to another one.
    settings: String,
    /// None once a line could not be set: the port is closed at once, also while other PTTs
    /// still have the interface, or none could open it anew (a serial port opens only once).
    hardware: Option<Hardware>,
    /// How many PTTs have each line on.
    on: [u32; 9],
}

impl Interface {
    /// Counts a PTT on `line` in or out; the line follows the first and the last.
    fn set(&mut self, line: u8, on: bool) -> io::Result<()> {
        let count = self.on[usize::from(line)];
        let others = if on { count } else { count.saturating_sub(1) };
        let done = if others == 0 { self.switch(line, on) } else { Ok(()) };
        // (one that could not be keyed is not on)
        self.on[usize::from(line)] = others + u32::from(on && done.is_ok());
        done
    }

    /// Sets the line of the hardware, which is given up when that fails.
    fn switch(&mut self, line: u8, on: bool) -> io::Result<()> {
        let Some(hardware) = &mut self.hardware else {
            let gone = "the port of the PTT has failed";
            return Err(io::Error::new(io::ErrorKind::NotConnected, gone));
        };
        let done = hardware.set(line, on);
        if done.is_err() {
            self.hardware = None;
        }
        done
    }

    /// A line could not be set: the next one to open the interface opens it anew.
    fn failed(&self) -> bool {
        self.hardware.is_none()
    }
}

type Shared = Arc<Mutex<Interface>>;

/// The interfaces open now; held while one is opened or closed, so that a port just let go can
/// be opened again.
static OPEN: Mutex<Vec<Shared>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The PTT of a modem: a line of an interface; none for VOX. Dropped, it lets the transmitter
/// go.
pub(crate) struct Ptt {
    interface: Option<Shared>,
    line: u8,
    on: bool,
}

impl Ptt {
    /// Opens the PTT of `p`, the transmitter off unless another modem keys it.
    pub(crate) fn open(p: &PttParams) -> Result<Ptt, OpenError> {
        let port = || {
            if p.port.is_empty() { Err(OpenError::NoPort) } else { Ok(p.port.as_str()) }
        };
        match p.kind {
            PttKind::None => Ok(Ptt { interface: None, line: 0, on: false }),
            PttKind::Rts | PttKind::Dtr => {
                let line = if p.kind == PttKind::Rts { RTS } else { DTR };
                let open = || Ok(Hardware::Serial(open_serial(&p.port, 9600)?));
                Ptt::join(&serial_name(port()?), "RTS, DTR", line, open)
            }
            PttKind::Civ => {
                let c = &p.civ;
                let settings = format!("CI-V {:02X}h, {:02X}h, {}", c.address, c.own, c.baudrate);
                let open = || {
                    let bus = Box::new(open_serial(&p.port, c.baudrate)?);
                    Ok(Hardware::Civ(Civ { bus, params: *c }))
                };
                Ptt::join(&serial_name(port()?), &settings, 0, open)
            }
            PttKind::Cm108 => {
                let name = if p.port.is_empty() { "CM108" } else { p.port.as_str() };
                let fail = |error: String| OpenError::Modem { port: name.to_string(), error };
                let api = hidapi::HidApi::new().map_err(|e| fail(e.to_string()))?;
                let mut list = cm108_devices(&api).into_iter();
                let Some((found, path)) = list.find(|(n, _)| p.port.is_empty() || *n == p.port)
                else {
                    return Err(fail("not found".to_string()));
                };
                let open = || {
                    let device = api.open_path(&path).map_err(|e| fail(e.to_string()))?;
                    Ok(Hardware::Cm108(device))
                };
                Ptt::join(&found, "CM108", p.gpio.clamp(1, 8), open)
            }
        }
    }

    /// A PTT on `line` of the interface `name`, which `open` opens unless another one has it
    /// open; [`OpenError::Shared`] if that one has other settings.
    fn join(
        name: &str,
        settings: &str,
        line: u8,
        open: impl FnOnce() -> Result<Hardware, OpenError>,
    ) -> Result<Ptt, OpenError> {
        let mut list = lock(&OPEN);
        let found = list.iter().find(|i| lock(i).name == name).cloned();
        let interface = match found {
            Some(i) => {
                let has = lock(&i).settings.clone();
                if has != settings {
                    return Err(OpenError::Shared { port: name.to_string(), settings: has });
                }
                i
            }
            None => {
                let i = Arc::new(Mutex::new(Interface {
                    name: name.to_string(),
                    settings: settings.to_string(),
                    hardware: Some(open()?),
                    on: [0; 9],
                }));
                list.push(Arc::clone(&i));
                i
            }
        };
        let ptt = Ptt { interface: Some(interface), line, on: false };
        // (if this fails, the interface is let go with `ptt`, which waits for the list)
        drop(list);
        ptt.start(name)?;
        Ok(ptt)
    }

    /// Switches the line off unless another PTT has it on.
    fn start(&self, name: &str) -> Result<(), OpenError> {
        let Some(i) = &self.interface else { return Ok(()) };
        let mut i = lock(i);
        if i.on[usize::from(self.line)] > 0 {
            return Ok(());
        }
        let done = i.switch(self.line, false);
        done.map_err(|e| OpenError::Modem { port: name.to_string(), error: e.to_string() })
    }

    /// Keys the transmitter or lets it go.
    pub(crate) fn set(&mut self, on: bool) -> io::Result<()> {
        let Some(i) = self.interface.as_ref().filter(|_| self.on != on) else { return Ok(()) };
        self.on = false;
        let (done, failed) = {
            let mut i = lock(i);
            (i.set(self.line, on), i.failed())
        };
        if failed {
            lock(&OPEN).retain(|o| !Arc::ptr_eq(o, i));
        }
        self.on = on && done.is_ok();
        done
    }
}

impl Drop for Ptt {
    fn drop(&mut self) {
        let _ = self.set(false);
        let Some(interface) = self.interface.take() else { return };
        // the last one closes it, before another can open it again
        let mut list = lock(&OPEN);
        if lock(&interface).failed() || Arc::strong_count(&interface) <= 2 {
            list.retain(|o| !Arc::ptr_eq(o, &interface));
        }
        drop(interface);
    }
}

/// A serial port under one name, however its case (Windows) or the link to it (Unix).
fn serial_name(port: &str) -> String {
    if cfg!(windows) { port.to_ascii_uppercase() } else { crate::line::resolved(port) }
}

/// Opens a serial port, both lines off: the other one may key an interface as well (or a
/// transceiver set to key by a line of its USB port).
fn open_serial(port: &str, rate: u32) -> Result<Box<dyn serialport::SerialPort>, OpenError> {
    let serial = |source| OpenError::Serial { port: port.to_string(), source };
    let mut open = serialport::new(port, rate)
        .dtr_on_open(false)
        .timeout(Duration::from_millis(100))
        .open()
        .map_err(serial)?;
    open.write_request_to_send(false)
        .and_then(|()| open.write_data_terminal_ready(false))
        .map_err(serial)?;
    Ok(open)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_by_name() {
        for k in PttKind::ALL {
            assert_eq!(PttKind::of_name(k.name()), k);
        }
        assert_eq!(PttKind::of_name("vox"), PttKind::None);
    }

    /// Two modems on one transceiver: the line is on as long as one of them sends. A second
    /// transceiver on the other line of the port goes its own way. The port is opened once,
    /// and again after all have let go or it has failed.
    #[test]
    fn an_interface_is_shared() {
        let (tx, rx) = std::sync::mpsc::channel();
        let fake = || Ok(Hardware::Fake(tx.clone()));
        let steps = || rx.try_iter().collect::<Vec<_>>();
        let join = |line| Ptt::join("SHARED", "a", line, fake).expect("open");
        let (mut a, mut b, mut c) = (join(RTS), join(RTS), join(DTR));
        assert_eq!(steps(), [(RTS, false), (RTS, false), (DTR, false)]);
        a.set(true).unwrap();
        b.set(true).unwrap();
        c.set(true).unwrap();
        a.set(true).unwrap();
        a.set(false).unwrap();
        assert_eq!(steps(), [(RTS, true), (DTR, true)]);
        // one that joins while the transmitter is keyed does not switch it off
        let d = join(RTS);
        drop(d);
        assert_eq!(steps(), []);
        drop(b);
        c.set(false).unwrap();
        assert_eq!(steps(), [(RTS, false), (DTR, false)]);
        let other = Ptt::join("SHARED", "b", RTS, fake);
        assert!(matches!(other, Err(OpenError::Shared { settings, .. }) if settings == "a"));
        let open = |name: &str| lock(&OPEN).iter().any(|i| lock(i).name == name);
        drop(a);
        assert!(open("SHARED"));
        drop(c);
        assert!(!open("SHARED"));

        // the port has gone: whoever opens it again does not get the old one
        let (gone, end) = std::sync::mpsc::channel();
        let mut a = Ptt::join("GONE", "a", RTS, || Ok(Hardware::Fake(gone))).unwrap();
        let mut b = Ptt::join("GONE", "a", RTS, || Err(OpenError::NoPort)).unwrap();
        drop(end);
        assert!(a.set(true).is_err() && !a.on && !open("GONE"));
        let mut again = Ptt::join("GONE", "a", RTS, fake).unwrap();
        assert!(b.set(true).is_err());
        drop(b);
        drop(a);
        assert!(open("GONE"));
        steps();
        again.set(true).unwrap();
        drop(again);
        assert_eq!(steps(), [(RTS, true), (RTS, false)]);
    }

    /// A serial port opens only once: as soon as it has failed it is closed, also while another
    /// modem has it, and that one is told when it sends.
    #[test]
    fn a_failed_port_is_closed_though_others_have_it() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut a = Ptt::join("ONCE", "a", RTS, || Ok(Hardware::Fake(tx))).unwrap();
        let mut b = Ptt::join("ONCE", "a", RTS, || Err(OpenError::NoPort)).unwrap();
        drop(rx);
        assert!(a.set(true).is_err());
        assert!(lock(b.interface.as_ref().unwrap()).hardware.is_none(), "closed");
        assert!(b.set(true).is_err_and(|e| e.kind() == io::ErrorKind::NotConnected));
    }

    #[test]
    fn cm108_reports() {
        assert_eq!(cm108_report(3, true), [0, 0, 4, 4, 0]);
        assert_eq!(cm108_report(3, false), [0, 0, 0, 4, 0]);
        assert_eq!(cm108_report(1, true), [0, 0, 1, 1, 0]);
        assert_eq!(cm108_report(8, true), [0, 0, 0x80, 0x80, 0]);
        // out of range: the nearest pin
        assert_eq!(cm108_report(0, true), [0, 0, 1, 1, 0]);
    }
}
