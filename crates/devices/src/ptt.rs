//! Keying the transmitter for the soundmodem: none (VOX of the transceiver or of the
//! interface), the RTS or DTR line of a serial port, a GPIO pin of a USB sound chip of
//! C-Media's CM108 family (CM108, CM119; interfaces such as the Digirig and the AIOC), or the
//! CI-V interface of an Icom transceiver ([`crate::civ`]).
//!
//! The CM108 takes the pins in a HID output report: a reserved byte, the levels of the pins,
//! the pins that are outputs, a reserved byte (GPIO1 is bit 0).

use std::io;
use std::time::Duration;

use crate::OpenError;
use crate::civ::{Civ, CivParams};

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

/// An open PTT.
pub(crate) enum Ptt {
    None,
    Serial { port: Box<dyn serialport::SerialPort>, rts: bool },
    Cm108 { device: hidapi::HidDevice, gpio: u8 },
    Civ(Civ),
}

impl Ptt {
    /// Opens the PTT of `p`, the transmitter off.
    pub(crate) fn open(p: &PttParams) -> Result<Ptt, OpenError> {
        let mut ptt = match p.kind {
            PttKind::None => Ptt::None,
            PttKind::Rts | PttKind::Dtr | PttKind::Civ => {
                if p.port.is_empty() {
                    return Err(OpenError::NoPort);
                }
                let civ = p.kind == PttKind::Civ;
                let serial = |source| OpenError::Serial { port: p.port.clone(), source };
                let rate = if civ { p.civ.baudrate } else { 9600 };
                let mut port = serialport::new(&p.port, rate)
                    .dtr_on_open(false)
                    .timeout(Duration::from_millis(100))
                    .open()
                    .map_err(serial)?;
                // both lines off: the other one may key an interface as well (or a transceiver
                // set to key by a line of its USB port)
                port.write_request_to_send(false)
                    .and_then(|()| port.write_data_terminal_ready(false))
                    .map_err(serial)?;
                if civ {
                    Ptt::Civ(Civ { bus: Box::new(port), params: p.civ })
                } else {
                    Ptt::Serial { port, rts: p.kind == PttKind::Rts }
                }
            }
            PttKind::Cm108 => {
                let name = if p.port.is_empty() { "CM108" } else { p.port.as_str() };
                let fail = |error: String| OpenError::Modem { port: name.to_string(), error };
                let api = hidapi::HidApi::new().map_err(|e| fail(e.to_string()))?;
                let list = cm108_devices(&api);
                let Some((_, path)) = list.iter().find(|(n, _)| p.port.is_empty() || *n == p.port)
                else {
                    return Err(fail("not found".to_string()));
                };
                let device = api.open_path(path).map_err(|e| fail(e.to_string()))?;
                Ptt::Cm108 { device, gpio: p.gpio }
            }
        };
        ptt.set(false)
            .map_err(|e| OpenError::Modem { port: p.port.clone(), error: e.to_string() })?;
        Ok(ptt)
    }

    /// Keys the transmitter or lets it go.
    pub(crate) fn set(&mut self, on: bool) -> io::Result<()> {
        match self {
            Ptt::None => Ok(()),
            Ptt::Serial { port, rts: true } => {
                port.write_request_to_send(on).map_err(io::Error::from)
            }
            Ptt::Serial { port, rts: false } => {
                port.write_data_terminal_ready(on).map_err(io::Error::from)
            }
            Ptt::Cm108 { device, gpio } => device
                .write(&cm108_report(*gpio, on))
                .map(|_| ())
                .map_err(|e| io::Error::new(io::ErrorKind::NotConnected, e.to_string())),
            Ptt::Civ(civ) => civ.set(on),
        }
    }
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
