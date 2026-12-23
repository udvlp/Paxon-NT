//! The USB packet radio modems AS296 and AS607 of AATiS (9600 and 4800 baud FSK, 1200 baud
//! AFSK), as DG1CPA's Linux driver `usb-as296-to-tty-d` drives them.
//!
//! The modem is a USB HID device (vendor 0x7355, product 0x0296 or 0x0607) with reports of
//! eight bytes. A feature report sets the mode and TXDELAY ([`config_report`]). The data are
//! KISS frames with the FlexNet CRC (type byte 0x20, [`encode`]), cut into output reports;
//! the input reports carry the received frames the same way, and now and then a status report
//! of their own ([`status_of`]: the firmware version; DCD, transmitter on, modem busy). Each
//! frame starts a report of its own, as the FlexNet driver AS296.DLL sends them; reading and
//! writing go through two handles of the modem, as there. The modem only keys the
//! transmitter: the host waits for a free channel (persistence and slot time, as the driver
//! does), and Paxon runs layer 2 as for KISS.
//!
//! [`Aatis`] is the protocol without I/O; [`open`] opens a modem as a [`Link`] for the TNC
//! device thread.

use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::kiss::{self, FEND, FESC, TFEND, TFESC};
use crate::tnc::{Link, Output, Pending, Protocol, TncParams};
use crate::{Detail, DeviceStatus, OpenError};

/// The USB vendor of the modems.
pub const VENDOR_ID: u16 = 0x7355;
/// The USB products: the modems by name.
pub const PRODUCTS: [(u16, &str); 2] = [(0x0296, "AS296"), (0x0607, "AS607")];

/// The length of a report.
pub const REPORT: usize = 8;

/// The modes as the driver names them, stored as the device's baud rate: 9600 and 4800 baud
/// FSK, 1200 baud AFSK, and the two modes for satellites with 9600 and 1200 baud in the two
/// directions (9612, 1296).
pub const MODES: [u32; 5] = [9600, 4800, 1200, 9612, 1296];

/// The type byte of a data frame with the FlexNet CRC (KISS port 2, command 0).
pub const TYPE_FLEX: u8 = 0x20;
/// The type byte of a status report.
const TYPE_STATUS: u8 = 0x21;

/// Status bits (byte 4 of a status report).
pub mod status {
    /// The modem cannot take data (firmware 1.0g and later).
    pub const BUSY: u8 = 0x02;
    /// Carrier on the channel.
    pub const DCD: u8 = 0x04;
    /// The transmitter is on.
    pub const PTT: u8 = 0x08;
}

/// The code of a mode in the feature report; 9600 baud for a value that is no mode.
pub fn mode_code(mode: u32) -> u8 {
    match mode {
        9612 => 1,
        1296 => 2,
        1200 => 3,
        4800 => 4,
        _ => 0,
    }
}

/// The feature report that sets the mode and TXDELAY (10 ms) for every speed; the RX delays
/// as the driver sets them.
pub fn config_report(mode: u32, tx_delay: u8) -> [u8; REPORT] {
    [0x10 | mode_code(mode), tx_delay, tx_delay, 2, 2, tx_delay, 2, FEND]
}

/// The table of the FlexNet CRC: for each byte 0x0F87 and the constants of its set bits.
const FLEX_TABLE: [u16; 256] = {
    const BITS: [u16; 8] = [0x1189, 0x2312, 0x4624, 0x8C48, 0x1081, 0x2102, 0x4204, 0x8408];
    let mut table = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut v = 0x0F87;
        let mut bit = 0;
        while bit < 8 {
            if i >> bit & 1 == 1 {
                v ^= BITS[bit];
            }
            bit += 1;
        }
        table[i] = v;
        i += 1;
    }
    table
};

/// The FlexNet CRC (RMNC KISS) of `data`, as Linux's `mkiss` computes it. Sent high byte
/// first after the data; over data and CRC it gives [`FLEX_CHECK`].
pub fn flex_crc(data: &[u8]) -> u16 {
    data.iter()
        .fold(0xFFFF, |crc: u16, &b| (crc << 8) ^ FLEX_TABLE[((crc >> 8) as u8 ^ b) as usize])
}

/// [`flex_crc`] of a frame with its CRC.
pub const FLEX_CHECK: u16 = 0x7070;

/// One frame (AX.25 without FCS) as the modem takes it: FEND, the type byte, the frame and the
/// CRC over both, escaped, FEND.
pub fn encode(frame: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(frame.len() + 3);
    data.push(TYPE_FLEX);
    data.extend_from_slice(frame);
    let crc = flex_crc(&data);
    data.extend_from_slice(&crc.to_be_bytes());
    let mut out = Vec::with_capacity(2 * data.len() + 2);
    out.push(FEND);
    for b in data {
        match b {
            FEND => out.extend_from_slice(&[FESC, TFEND]),
            FESC => out.extend_from_slice(&[FESC, TFESC]),
            _ => out.push(b),
        }
    }
    out.push(FEND);
    out
}

/// Fills `data` with FEND up to whole reports: FENDs between frames are no frame.
pub fn pad(data: &mut Vec<u8>) {
    let rest = data.len() % REPORT;
    if rest != 0 {
        data.resize(data.len() + REPORT - rest, FEND);
    }
}

/// The version of the modem's firmware and the status byte of a status report
/// (`C0 21 .. version status .. .. C0`, as AS296.DLL reads it); None for a report of data.
pub fn status_of(report: &[u8]) -> Option<(u8, u8)> {
    match report {
        [FEND, TYPE_STATUS, _, v, s, _, _, FEND] => Some((*v, *s)),
        _ => None,
    }
}

/// The firmware version as the sticker on the modem's CPU names it: version 1 is "1.0",
/// version 2 "1.0a", 4 "1.0c" and so on (AATiS' errata); another number as it is.
pub fn firmware_name(version: u8) -> String {
    match version {
        1 => "1.0".to_string(),
        2..=27 => format!("1.0{}", char::from(b'a' + version - 2)),
        v => v.to_string(),
    }
}

/// The modem for the TNC device thread.
#[derive(Debug, Clone)]
pub struct Aatis {
    params: TncParams,
    decoder: kiss::Decoder,
    /// Frames waiting for a free channel.
    queue: VecDeque<Vec<u8>>,
    /// The last status the modem reported.
    status: u8,
    /// When the channel is looked at again; None while nothing waits.
    next_try: Option<Instant>,
    /// State of the random numbers of the persistence.
    random: u32,
    /// Frames whose CRC did not fit (the debug log tells the first).
    bad_crc: u64,
    /// Under DAMA: send at once, without looking at the DCD (as FlexNet).
    dama: bool,
    /// The status text of the modem when ready; with the firmware version once it is known.
    ready_text: String,
    /// The firmware version of the last status report.
    firmware: Option<u8>,
}

impl Aatis {
    pub fn new(params: &TncParams) -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x2545_F491, |d| d.subsec_nanos() ^ d.as_secs() as u32);
        Self::with_seed(params, seed)
    }

    /// With the random numbers of the persistence starting at `seed` (tests).
    pub fn with_seed(params: &TncParams, seed: u32) -> Self {
        Aatis {
            params: params.clone(),
            decoder: kiss::Decoder::new(TYPE_FLEX >> 4),
            queue: VecDeque::new(),
            status: 0,
            next_try: None,
            dama: false,
            random: seed | 1,
            bad_crc: 0,
            ready_text: ready_text(params),
            firmware: None,
        }
    }

    /// A random byte (xorshift).
    fn random_byte(&mut self) -> u8 {
        let mut x = self.random;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.random = x;
        (x >> 24) as u8
    }

    fn slot(&self) -> Duration {
        Duration::from_millis(10 * u64::from(self.params.slot_time.max(1)))
    }

    /// Another station is sending: carrier without our own transmitter.
    fn channel_busy(&self) -> bool {
        self.status & status::DCD != 0 && self.status & status::PTT == 0
    }

    fn report(&mut self, report: &[u8], out: &mut Output) {
        if let Some((version, s)) = status_of(report) {
            self.status = s;
            if self.firmware != Some(version) {
                self.firmware = Some(version);
                let firmware = firmware_name(version);
                out.debug(format!("AATiS: Firmware {firmware}"));
                let text = format!("{}, Firmware {firmware}", self.ready_text);
                out.status = Some((DeviceStatus::Ready, Detail::Text(text)));
            }
            return;
        }
        let bad_crc = &mut self.bad_crc;
        self.decoder.input(report, |f| {
            let mut whole = Vec::with_capacity(f.len() + 1);
            whole.push(TYPE_FLEX);
            whole.extend_from_slice(&f);
            if f.len() > 2 && flex_crc(&whole) == FLEX_CHECK {
                out.received(f[..f.len() - 2].to_vec());
            } else {
                if *bad_crc == 0 {
                    out.debug("AATiS: Rahmen mit falscher Prüfsumme verworfen");
                }
                *bad_crc += 1;
            }
        });
    }
}

impl Protocol for Aatis {
    fn start(&mut self, _now: Instant, _out: &mut Output) {
        self.decoder = kiss::Decoder::new(TYPE_FLEX >> 4);
        self.queue.clear();
        self.status = 0;
        self.next_try = None;
        self.firmware = None;
    }

    /// Reports as they came; a status report on its own, the others are KISS.
    fn input(&mut self, data: &[u8], _now: Instant, out: &mut Output) {
        for report in data.chunks(REPORT) {
            self.report(report, out);
        }
    }

    fn set_dama(&mut self, on: bool, _out: &mut Output) {
        self.dama = on;
    }

    /// (The modem finishes by itself what it has been given.)
    fn pending(&self, _now: Instant) -> Pending {
        if self.queue.is_empty() { Pending::Nothing } else { Pending::Waiting }
    }

    fn send(&mut self, frames: &[Vec<u8>], now: Instant, _out: &mut Output) {
        self.queue.extend(frames.iter().cloned());
        ax25::drop_outdated(&mut self.queue);
        if !self.queue.is_empty() && self.next_try.is_none() {
            self.next_try = Some(now);
        }
    }

    /// p-persistence: on a free channel the waiting frames go out with a chance of
    /// (persistence + 1) / 256, otherwise after a slot time the channel is looked at again.
    /// Full duplex sends at once, and so does DAMA without looking at the DCD (as FlexNet: the
    /// master's poll has given us the channel); a modem that reports itself busy is waited for.
    fn service(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        let next = self.next_try?;
        if self.queue.is_empty() {
            self.next_try = None;
            return None;
        }
        if now < next {
            return Some(next - now);
        }
        let busy = self.status & status::BUSY != 0
            || (!self.params.full_duplex && !self.dama && self.channel_busy());
        let go = !busy
            && (self.params.full_duplex
                || self.dama
                || self.random_byte() <= self.params.persistence);
        if !go {
            let slot = self.slot();
            self.next_try = Some(now + slot);
            return Some(slot);
        }
        // each frame in reports of its own: the modem takes nothing after the FEND that ends a
        // frame in the same report (a second frame there never went on air)
        for f in self.queue.drain(..) {
            out.write.extend(encode(&f));
            pad(&mut out.write);
        }
        self.next_try = None;
        None
    }
}

/// The modems on the USB, by name ("AS296"; the second of a kind "AS296 (2)").
pub fn list_modems() -> Vec<String> {
    let Ok(api) = hidapi::HidApi::new() else { return Vec::new() };
    modems(&api).into_iter().map(|(name, _)| name).collect()
}

/// The modems of `api` with their names and paths, in the order of the system.
fn modems(api: &hidapi::HidApi) -> Vec<(String, std::ffi::CString)> {
    let mut found: Vec<(String, std::ffi::CString)> = Vec::new();
    for d in api.device_list().filter(|d| d.vendor_id() == VENDOR_ID) {
        let Some(&(_, kind)) = PRODUCTS.iter().find(|(p, _)| *p == d.product_id()) else {
            continue;
        };
        // one device can have several HID interfaces (collections): one entry per path
        if found.iter().any(|(_, p)| p.as_c_str() == d.path()) {
            continue;
        }
        let n = found.iter().filter(|(name, _)| name.split(' ').next() == Some(kind)).count();
        let name = if n == 0 { kind.to_string() } else { format!("{kind} ({})", n + 1) };
        found.push((name, d.path().to_owned()));
    }
    found
}

/// How long a read with a handle of its own waits for a report before it returns without one
/// (so that the reader thread sees its end in time).
const READ_WAIT_MS: i32 = 50;

/// How long a read without a report waiting pauses before it returns, where reading and
/// writing share one handle (the system opens the modem only once: macOS): the read only
/// looks (without waiting under the lock), the pause is outside the lock, so that a frame to
/// send (a write per 8 bytes) is never held up by it. hidapi keeps the reports that come
/// meanwhile.
const READ_PAUSE: Duration = Duration::from_millis(4);

/// Opens the modem `name` of [`list_modems`] (empty: the first one found) in the mode and with
/// the TXDELAY of `params`: a [`Link`] whose reads each return one report and whose writes
/// take whole reports (a rest is filled with FEND).
pub fn open(params: &TncParams) -> Result<Link, OpenError> {
    let name = if params.port.is_empty() { "AATiS" } else { params.port.as_str() };
    let fail = |error: String| OpenError::Modem { port: name.to_string(), error };
    let api = hidapi::HidApi::new().map_err(|e| fail(e.to_string()))?;
    let list = modems(&api);
    let Some((_, path)) = list.iter().find(|(n, _)| params.port.is_empty() || *n == params.port)
    else {
        return Err(fail("not found".to_string()));
    };
    let device = api.open_path(path).map_err(|e| fail(e.to_string()))?;
    // report ID 0 in front: the modem has unnumbered reports
    let mut feature = vec![0u8];
    feature.extend(config_report(params.baudrate, params.tx_delay));
    device.send_feature_report(&feature).map_err(|e| fail(e.to_string()))?;
    // reading and writing through handles of their own, as the FlexNet driver AS296.DLL
    // does, so that neither waits for the other; one shared handle where the system opens
    // the modem only once
    let device = Arc::new(Mutex::new(device));
    let (reader, own) = match api.open_path(path) {
        Ok(r) => (Arc::new(Mutex::new(r)), true),
        Err(_) => (Arc::clone(&device), false),
    };
    Ok(Link::new(
        Box::new(Reader { device: reader, own }),
        Box::new(Writer { device, pending: Vec::new() }),
    ))
}

/// An error of the modem: taken for the device having gone, so that it is opened again
/// (hidapi does not tell the cases apart).
fn gone(e: hidapi::HidError) -> io::Error {
    io::Error::new(ErrorKind::NotConnected, e.to_string())
}

fn lock(device: &Mutex<hidapi::HidDevice>) -> std::sync::MutexGuard<'_, hidapi::HidDevice> {
    device.lock().unwrap_or_else(|e| e.into_inner())
}

struct Reader {
    device: Arc<Mutex<hidapi::HidDevice>>,
    /// The handle is the reader's own (the writer has another one).
    own: bool,
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut report = [0u8; 64];
        let wait = if self.own { READ_WAIT_MS } else { 0 };
        let n = lock(&self.device).read_timeout(&mut report, wait).map_err(gone)?;
        if n == 0 {
            if !self.own {
                std::thread::sleep(READ_PAUSE);
            }
            return Err(ErrorKind::TimedOut.into());
        }
        let n = n.min(buf.len());
        buf[..n].copy_from_slice(&report[..n]);
        Ok(n)
    }
}

struct Writer {
    device: Arc<Mutex<hidapi::HidDevice>>,
    /// Bytes of a report not yet whole.
    pending: Vec<u8>,
}

impl Writer {
    fn send(&mut self, data: &[u8]) -> io::Result<()> {
        let mut report = [0u8; REPORT + 1];
        report[1..1 + data.len()].copy_from_slice(data);
        report[1 + data.len()..].fill(FEND);
        lock(&self.device).write(&report).map_err(gone)?;
        Ok(())
    }
}

impl Write for Writer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(buf);
        while self.pending.len() >= REPORT {
            let report: Vec<u8> = self.pending.drain(..REPORT).collect();
            self.send(&report)?;
        }
        Ok(buf.len())
    }

    /// A report not yet whole goes out filled with FEND.
    fn flush(&mut self) -> io::Result<()> {
        if !self.pending.is_empty() {
            let rest = std::mem::take(&mut self.pending);
            self.send(&rest)?;
        }
        Ok(())
    }
}

/// The status text of a modem that is ready.
pub fn ready_text(params: &TncParams) -> String {
    let name = if params.port.is_empty() { "AATiS" } else { params.port.as_str() };
    format!("{name}, {}", mode_name(params.baudrate))
}

/// A mode as the dialog and the status show it: "9600", "9600/1200" for 9612.
pub fn mode_name(mode: u32) -> String {
    match mode {
        9612 => "9600/1200".to_string(),
        1296 => "1200/9600".to_string(),
        m => m.to_string(),
    }
}

/// The mode of a name of [`mode_name`]; None for another text.
pub fn mode_of_name(name: &str) -> Option<u32> {
    MODES.into_iter().find(|&m| mode_name(m) == name.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DG1CPA's driver sends this frame to tell Linux's KISS driver the CRC.
    const DRIVER_FRAME: [u8; 20] = [
        0xC0, 0x20, 0x88, 0x84, 0x60, 0x86, 0x90, 0xB4, 0x74, 0x88, 0x8E, 0x62, 0x86, 0xA0, 0x82,
        0xF5, 0x1F, 0xE7, 0x91, 0xC0,
    ];

    fn params() -> TncParams {
        TncParams { persistence: 255, ..TncParams::default() }
    }

    #[test]
    fn the_crc_is_that_of_the_driver() {
        assert_eq!(flex_crc(&DRIVER_FRAME[1..17]), 0xE791);
        assert_eq!(flex_crc(&DRIVER_FRAME[1..19]), FLEX_CHECK);
        assert_eq!(encode(&DRIVER_FRAME[2..17]), DRIVER_FRAME);
        // the first values of mkiss's table
        assert_eq!(FLEX_TABLE[..4], [0x0F87, 0x1E0E, 0x2C95, 0x3D1C]);
        assert_eq!(FLEX_TABLE[8..12], [0x83CF, 0x9246, 0xA0DD, 0xB154]);
        assert_eq!(FLEX_TABLE[16..20], [0x1F06, 0x0E8F, 0x3C14, 0x2D9D]);
    }

    #[test]
    fn the_config_report_names_mode_and_tx_delay() {
        assert_eq!(config_report(9600, 24), [0x10, 24, 24, 2, 2, 24, 2, 0xC0]);
        assert_eq!(config_report(1200, 30)[0], 0x13);
        assert_eq!(config_report(4800, 0)[0], 0x14);
        assert_eq!(config_report(9612, 0)[0], 0x11);
        assert_eq!(config_report(1296, 0)[0], 0x12);
        assert_eq!(config_report(19200, 0)[0], 0x10);
        for m in MODES {
            assert_eq!(mode_of_name(&mode_name(m)), Some(m));
        }
    }

    fn frame(len: usize) -> Vec<u8> {
        // FEND and FESC inside, escaped on the way
        (0..len).map(|i| [0x96, 0xC0, 0xDB, 0x03][i % 4]).collect()
    }

    #[test]
    fn frames_go_out_in_whole_reports_and_come_back() {
        let now = Instant::now();
        let mut a = Aatis::with_seed(&params(), 7);
        let mut out = Output::default();
        a.start(now, &mut out);
        a.send(&[frame(20), frame(31)], now, &mut out);
        // closing waits for them to go to the modem
        assert_eq!(a.pending(now), Pending::Waiting);
        assert_eq!(a.service(now, &mut out), None);
        assert_eq!(a.pending(now), Pending::Nothing);
        assert_eq!(out.write.len() % REPORT, 0);
        assert_eq!(*out.write.last().unwrap(), FEND);
        // the second frame starts a report of its own
        let first = encode(&frame(20));
        let second = first.len().div_ceil(REPORT) * REPORT;
        assert_eq!(out.write[..first.len()], first);
        assert!(out.write[first.len()..second].iter().all(|&b| b == FEND));
        assert_eq!(out.write[second..second + 2], [FEND, TYPE_FLEX]);

        let mut back = Aatis::with_seed(&params(), 1);
        let mut got = Output::default();
        // a status report between the data changes nothing of them
        let mut wire = out.write.clone();
        wire.splice(8..8, [0xC0, 0x21, 0, 0, status::DCD, 0, 0, 0xC0]);
        back.input(&wire, now, &mut got);
        assert_eq!(got.frames, vec![frame(20), frame(31)]);
        assert_eq!(back.status, status::DCD);
    }

    #[test]
    fn a_frame_with_a_wrong_crc_is_dropped() {
        let now = Instant::now();
        let mut a = Aatis::with_seed(&params(), 1);
        let mut wire = encode(&frame(20));
        let n = wire.len();
        wire[n - 2] ^= 1;
        pad(&mut wire);
        let mut out = Output::default();
        a.input(&wire, now, &mut out);
        assert!(out.frames.is_empty());
        assert_eq!(out.debug.len(), 1);
    }

    /// The status report names the firmware: the status text shows it once, as the sticker
    /// on the CPU does.
    #[test]
    fn the_firmware_version_goes_into_the_status() {
        let now = Instant::now();
        let p = TncParams { port: "AS296".into(), baudrate: 1200, ..params() };
        let mut a = Aatis::with_seed(&p, 1);
        let mut out = Output::default();
        a.input(&[0xC0, 0x21, 0, 4, status::DCD, 0, 0, 0xC0], now, &mut out);
        assert_eq!(a.status, status::DCD);
        let ready = Detail::Text("AS296, 1200, Firmware 1.0c".into());
        assert_eq!(out.status, Some((DeviceStatus::Ready, ready)));
        assert_eq!(out.debug.len(), 1);
        let mut again = Output::default();
        a.input(&[0xC0, 0x21, 0, 4, 0, 0, 0, 0xC0], now, &mut again);
        assert_eq!((again.status, again.debug.len(), a.status), (None, 0, 0));
        assert_eq!(firmware_name(1), "1.0");
        assert_eq!(firmware_name(8), "1.0g");
        assert_eq!(firmware_name(200), "200");
    }

    #[test]
    fn a_busy_channel_is_waited_for() {
        let now = Instant::now();
        let p = TncParams { slot_time: 5, ..params() };
        let mut a = Aatis::with_seed(&p, 1);
        let mut out = Output::default();
        a.input(&[0xC0, 0x21, 0, 0, status::DCD, 0, 0, 0xC0], now, &mut out);
        a.send(&[frame(20)], now, &mut out);
        assert_eq!(a.service(now, &mut out), Some(Duration::from_millis(50)));
        assert!(out.write.is_empty());
        // our own transmitter on: no other station
        a.input(&[0xC0, 0x21, 0, 0, status::DCD | status::PTT, 0, 0, 0xC0], now, &mut out);
        let later = now + Duration::from_millis(50);
        assert_eq!(a.service(later, &mut out), None);
        assert!(!out.write.is_empty());
    }

    #[test]
    fn a_busy_modem_is_waited_for_also_in_full_duplex() {
        let now = Instant::now();
        let p = TncParams { full_duplex: true, ..params() };
        let mut a = Aatis::with_seed(&p, 1);
        let mut out = Output::default();
        a.input(&[0xC0, 0x21, 0, 0, status::BUSY | status::DCD, 0, 0, 0xC0], now, &mut out);
        a.send(&[frame(20)], now, &mut out);
        assert!(a.service(now, &mut out).is_some());
        a.input(&[0xC0, 0x21, 0, 0, status::DCD, 0, 0, 0xC0], now, &mut out);
        assert_eq!(a.service(now + Duration::from_secs(1), &mut out), None);
        assert!(!out.write.is_empty());
    }

    /// The HID layer of the system lists its devices; a modem that is not there is not opened.
    #[test]
    fn a_modem_that_is_not_there_is_not_opened() {
        let names = list_modems();
        assert!(names.iter().all(|n| n.starts_with("AS296") || n.starts_with("AS607")));
        let p = TncParams { port: "AS296 (99)".to_string(), ..params() };
        match open(&p) {
            Err(OpenError::Modem { port, .. }) => assert_eq!(port, "AS296 (99)"),
            Err(e) => panic!("{e}"),
            Ok(_) => panic!("opened"),
        }
    }

    #[test]
    fn persistence_sends_in_some_slots_only() {
        let now = Instant::now();
        let p = TncParams { persistence: 63, ..params() };
        let mut a = Aatis::with_seed(&p, 12345);
        let mut out = Output::default();
        let (mut tries, mut sent) = (0, 0);
        for i in 0..400u64 {
            let t = now + Duration::from_secs(i);
            a.send(&[frame(16)], t, &mut out);
            tries += 1;
            if a.service(t, &mut out).is_none() {
                sent += 1;
            }
            a.queue.clear();
            a.next_try = None;
        }
        // a quarter, give or take
        assert!((60..=140).contains(&sent), "{sent} of {tries}");
    }

    #[test]
    fn dama_sends_at_once_also_with_dcd() {
        let now = Instant::now();
        let p = TncParams { persistence: 0, ..params() };
        let mut a = Aatis::with_seed(&p, 12345);
        let mut out = Output::default();
        a.set_dama(true, &mut out);
        for i in 0..50u64 {
            let t = now + Duration::from_secs(i);
            a.send(&[frame(16)], t, &mut out);
            assert!(a.service(t, &mut out).is_none(), "sent at try {i}");
        }
        // the master's carrier still there: as FlexNet, no waiting for it
        a.input(&[0xC0, 0x21, 0, 0, status::DCD, 0, 0, 0xC0], now, &mut out);
        a.send(&[frame(16)], now, &mut out);
        assert!(a.service(now, &mut out).is_none());
        // a modem that cannot take data is still waited for
        a.input(&[0xC0, 0x21, 0, 0, status::BUSY, 0, 0, 0xC0], now, &mut out);
        a.send(&[frame(16)], now, &mut out);
        assert!(a.service(now, &mut out).is_some());
    }
}
