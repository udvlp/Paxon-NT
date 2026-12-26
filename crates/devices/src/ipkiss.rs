//! IPKISS: a TNC4e of DL1GJI's on the network. It has an IP address for each of its radio ports
//! and puts what comes there on the air, frames as AXIP ([`crate::axip`]) or AXUDP
//! ([`crate::axudp`]) carry them, and sends what it hears to the one computer it was told. It
//! does the channel access, layer 2 runs in Paxon, as with KISS. A device serves one radio port:
//! one address.
//!
//! So the device is that of [`crate::axudp`], over UDP (port 93) or a raw socket, with two
//! things more:
//!
//! - The parameters of KISS go to the TNC as packets of their own, shorter than any frame: a
//!   command and its value, two bytes each, the higher first, then the FCS that every packet has.
//!   Times are in ms. (X)NET, its master with the option `p`, was recorded sending them
//!   (`docs/node/ipkiss.md`).
//! - The TNC may run without checksums (`ipkiss -c`): the two bytes of the FCS are there, but
//!   hold anything. Then they are not looked at ([`IpkissParams::crc`]); ours are always right.
//!
//! Nothing tells that a packet has arrived or that the TNC was switched off in the meantime. So
//! the parameters go out again every minute ([`REPEAT`]), and at once after the TNC has reported
//! a reset. With them it is asked for its version and the baud rate of its modem, which the
//! status shows once it answers; the device runs without an answer, too.
//!
//! Calibrating is left out: the description of the TNC gives the time in ms, (X)NET sends
//! minutes, and a transmitter that stays on is no way to find out.

use std::time::{Duration, Instant};

use crate::axudp::{AxudpDevice, Carrier, Discard, Peer, decode, encode};
use crate::fcs::check_fcs;
use crate::shutdown::CloseLimits;
use crate::{DEFAULT_AX25_PARAMS, Detail, Device, EventSink};

/// The UDP port of AXUDP on the TNC, and that it sends to.
pub const DEFAULT_PORT: u16 = 93;

/// Commands to the TNC, as with KISS.
pub const TX_DELAY: u16 = 0x01;
pub const PERSISTENCE: u16 = 0x02;
pub const SLOT_TIME: u16 = 0x03;
pub const TX_TAIL: u16 = 0x04;
pub const FULL_DUPLEX: u16 = 0x05;
/// The channel access of a DAMA master (Paxon has it off, see [`Device::set_dama`]).
pub const DAMA: u16 = 0x06;
/// The baud rate of the modem, in units of 100 Hz.
pub const BAUD_RATE: u16 = 0x07;
/// From the TNC: it has been reset, and the version of its program (117: 1.17).
pub const WAS_RESET: u16 = 0x0C;
/// The version of the program, a number or a text.
pub const VERSION: u16 = 0x0100;
/// The mark of a question; the answer may have it as well.
pub const ASK: u16 = 0x8000;
/// The mark of a value of four bytes, after two that say nothing.
pub const LONG: u16 = 0x4000;

/// The parameters go out again after this time.
pub const REPEAT: Duration = Duration::from_secs(60);
/// A TNC that reports one reset after the other gets them this often at most.
const AFTER_RESET: Duration = Duration::from_secs(1);
/// Characters of a version kept.
const MAX_VERSION: usize = 40;

/// Settings of an IPKISS device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpkissParams {
    /// Name or IPv4 address of the radio port of the TNC.
    pub host: String,
    /// The name shown in place of the address; empty for none.
    pub name: String,
    /// AXIP instead of AXUDP; the ports are unused then.
    pub axip: bool,
    pub remote_port: u16,
    pub local_port: u16,
    /// The TNC sends an FCS; false: its last two bytes are not looked at.
    pub crc: bool,
    /// 10 ms
    pub tx_delay: u8,
    pub persistence: u8,
    /// 10 ms
    pub slot_time: u8,
    /// 10 ms
    pub tx_tail: u8,
    pub full_duplex: bool,
    /// Layer 2 parameters (see [`DEFAULT_AX25_PARAMS`]).
    pub ax25: String,
}

impl Default for IpkissParams {
    fn default() -> Self {
        IpkissParams {
            host: String::new(),
            name: String::new(),
            axip: false,
            remote_port: DEFAULT_PORT,
            local_port: DEFAULT_PORT,
            crc: true,
            tx_delay: 25,
            persistence: 63,
            slot_time: 10,
            tx_tail: 3,
            full_duplex: false,
            ax25: DEFAULT_AX25_PARAMS.to_string(),
        }
    }
}

impl IpkissParams {
    /// Shown as the radio channel's name: "IPKISS" and the device's name, without one the
    /// address of the radio port.
    pub fn radio_name(&self) -> String {
        match self.name.trim() {
            "" => format!("IPKISS {}", self.host.trim()),
            name => format!("IPKISS {name}"),
        }
    }

    /// Stored (UI channel, connect history, the node's settings): the address of the radio port.
    pub fn radio_id(&self) -> String {
        format!("IPKISS:{}", self.host.trim().to_lowercase())
    }

    /// The device has to be opened again for `new` (otherwise only its name and the layer 2
    /// parameters change).
    pub fn needs_restart(&self, new: &IpkissParams) -> bool {
        let transport = |p: &IpkissParams| IpkissParams {
            name: String::new(),
            ax25: String::new(),
            ..p.clone()
        };
        transport(self) != transport(new)
    }
}

impl From<IpkissParams> for Peer {
    fn from(p: IpkissParams) -> Peer {
        Peer {
            carrier: if p.axip { Carrier::Ip } else { Carrier::Udp(p.local_port) },
            radio_name: p.radio_name(),
            radio_id: p.radio_id(),
            ready_text: String::new(),
            remote_port: if p.axip { 0 } else { p.remote_port },
            // the parameters do that
            keepalive: 0,
            host: p.host.clone(),
            tnc: Some(Master::new(p)),
        }
    }
}

/// The packet with `command` and its value.
pub fn command(command: u16, value: u16) -> Vec<u8> {
    let mut data = command.to_be_bytes().to_vec();
    data.extend(value.to_be_bytes());
    encode(&data)
}

/// What a TNC says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// It has been reset.
    Reset {
        version: Option<String>,
    },
    Version(String),
    /// Of its modem.
    BaudRate(u32),
    /// Something else, or an echo of what it was asked.
    Other,
}

/// The report in a packet; None: it is none, but perhaps a frame. Reports have the length of a
/// command, with or without the FCS (it is not looked at, (X)NET does not either). Only a version
/// can be longer; its first byte is no part of an address.
pub fn report(packet: &[u8]) -> Option<Report> {
    let &[a, b, ref rest @ ..] = packet else { return None };
    let code = u16::from_be_bytes([a, b]);
    let kind = code & !ASK;
    let rest = if check_fcs(packet) { &rest[..rest.len().saturating_sub(2)] } else { rest };
    if kind == VERSION {
        return Some(version(rest).map_or(Report::Other, Report::Version));
    }
    let known = matches!(packet.len(), 4 | 6)
        || matches!(packet.len(), 8 | 10) && kind & LONG != 0 && rest[..2] == [0, 0];
    if !known {
        return None;
    }
    let rate = |r: u32| if r > 0 { Report::BaudRate(r) } else { Report::Other };
    Some(match (kind, rest) {
        (WAS_RESET, _) => Report::Reset { version: version(rest) },
        (BAUD_RATE, &[a, b, ..]) => rate(u32::from(u16::from_be_bytes([a, b])) * 100),
        (c, &[_, _, a, b, c4, d, ..]) if c == LONG | BAUD_RATE => {
            rate(u32::from_be_bytes([a, b, c4, d]))
        }
        _ => Report::Other,
    })
}

/// The version in a report: a number (117: 1.17) or a text.
fn version(value: &[u8]) -> Option<String> {
    if let &[0, n] | &[0, n, _, _] = value {
        return (n > 0).then(|| format!("{}.{:02}", n / 100, n % 100));
    }
    let printable = |b: &u8| (0x20..0x7F).contains(b);
    let text: Vec<u8> = value.iter().copied().take_while(printable).take(MAX_VERSION).collect();
    let text = String::from_utf8_lossy(&text).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Paxon's side towards the TNC, without the socket.
#[derive(Debug, Clone)]
pub(crate) struct Master {
    params: IpkissParams,
    dama: bool,
    /// When the parameters go out; None: at once.
    next: Option<Instant>,
    /// When they last did.
    sent: Option<Instant>,
    version: Option<String>,
    baud_rate: Option<u32>,
}

impl Master {
    pub fn new(params: IpkissParams) -> Self {
        Master { params, dama: false, next: None, sent: None, version: None, baud_rate: None }
    }

    /// The parameters go out at once, to an address that has not got them.
    pub fn restart(&mut self) {
        (self.next, self.sent) = (None, None);
    }

    /// Persistence 255 and slot time 0 under a DAMA master, otherwise as set.
    fn channel_access(&self) -> [Vec<u8>; 2] {
        let p = &self.params;
        let (persistence, slot) = if self.dama { (255, 0) } else { (p.persistence, p.slot_time) };
        [command(PERSISTENCE, persistence.into()), command(SLOT_TIME, u16::from(slot) * 10)]
    }

    /// What goes to the TNC now: every minute the parameters and the questions.
    pub fn due(&mut self, now: Instant) -> Vec<Vec<u8>> {
        if self.next.is_some_and(|t| now < t) {
            return Vec::new();
        }
        (self.next, self.sent) = (Some(now + REPEAT), Some(now));
        let p = &self.params;
        let mut out = vec![command(TX_DELAY, u16::from(p.tx_delay) * 10)];
        out.extend(self.channel_access());
        out.push(command(TX_TAIL, u16::from(p.tx_tail) * 10));
        out.push(command(FULL_DUPLEX, p.full_duplex.into()));
        // (another master may have left it on)
        out.push(command(DAMA, 0));
        out.push(command(ASK | BAUD_RATE, 0));
        out.push(command(ASK | VERSION, 0));
        out
    }

    /// How long until [`Self::due`] has something.
    pub fn wait(&self, now: Instant) -> Duration {
        self.next.map_or(Duration::ZERO, |t| t.saturating_duration_since(now))
    }

    /// A DAMA master controls the channel, or no longer: what the TNC gets.
    pub fn set_dama(&mut self, on: bool) -> Vec<Vec<u8>> {
        self.dama = on;
        self.channel_access().into()
    }

    /// A packet of the TNC. True: it was a report and no frame.
    pub fn take_report(&mut self, packet: &[u8], now: Instant) -> bool {
        match report(packet) {
            None => return false,
            Some(Report::Reset { version }) => {
                self.version = version.or(self.version.take());
                self.next = Some(self.sent.map_or(now, |t| now.max(t + AFTER_RESET)));
            }
            Some(Report::Version(v)) => self.version = Some(v),
            Some(Report::BaudRate(r)) => self.baud_rate = Some(r),
            Some(Report::Other) => {}
        }
        true
    }

    /// The frame in a packet.
    pub fn decode<'a>(&self, packet: &'a [u8]) -> Result<&'a [u8], Discard> {
        match decode(packet) {
            Err(Discard::BadFcs) if !self.params.crc => Ok(&packet[..packet.len() - 2]),
            r => r,
        }
    }

    /// What goes with the status "Ready": what the TNC has reported.
    pub fn ready(&self) -> Detail {
        let version = self.version.as_ref().map(|v| format!("TNC {v}"));
        let rate = self.baud_rate.map(|r| format!("{r} Bd"));
        let told: Vec<String> = version.into_iter().chain(rate).collect();
        Detail::Text(told.join(", "))
    }
}

/// A running IPKISS device.
pub struct IpkissDevice(AxudpDevice);

impl IpkissDevice {
    /// Starts the device thread, which reports as that of [`AxudpDevice::open`].
    pub fn open(params: IpkissParams, events: EventSink) -> Self {
        IpkissDevice(AxudpDevice::open_peer(params, events))
    }

    /// How long [`Device::close`] waits for the device thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.0.set_close_limits(limits);
    }
}

impl Device for IpkissDevice {
    fn send(&self, frames: Vec<Vec<u8>>) -> bool {
        self.0.send(frames)
    }

    fn set_dama(&self, on: bool) {
        self.0.set_dama(on);
    }

    fn close(&mut self) {
        self.0.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::free_port;
    use crate::{DeviceEvent, DeviceStatus};
    use std::net::{Ipv4Addr, UdpSocket};
    use std::sync::mpsc::{self, Receiver};

    /// UI frame DL1ABC -> CQ, PID F0, "hi"
    fn frame() -> Vec<u8> {
        let mut f = Vec::new();
        for (call, ssid) in [("CQ    ", 0xE0), ("DL1ABC", 0x61)] {
            f.extend(call.bytes().map(|b| b << 1));
            f.push(ssid);
        }
        f.extend_from_slice(&[0x03, 0xF0, b'h', b'i']);
        f
    }

    /// The packets are byte for byte those recorded from (X)NET 1.39 with
    /// `attach ip0 axudp 1 1 p ...`.
    #[test]
    fn commands_are_those_of_xnet() {
        for (code, value, wire) in [
            (TX_DELAY, 250, [0x00, 0x01, 0x00, 0xFA, 0xD7, 0xFE]),
            (PERSISTENCE, 64, [0x00, 0x02, 0x00, 0x40, 0x62, 0x0B]),
            (SLOT_TIME, 100, [0x00, 0x03, 0x00, 0x64, 0x98, 0x36]),
            (FULL_DUPLEX, 1, [0x00, 0x05, 0x00, 0x01, 0xEA, 0xD4]),
            (DAMA, 0, [0x00, 0x06, 0x00, 0x00, 0x07, 0x2A]),
            (ASK | BAUD_RATE, 0, [0x80, 0x07, 0x00, 0x00, 0xB5, 0x5D]),
            (ASK | VERSION, 0, [0x81, 0x00, 0x00, 0x00, 0x0B, 0xCD]),
        ] {
            assert_eq!(command(code, value), wire, "{code:04X}");
        }
    }

    #[test]
    fn reports_with_and_without_fcs() {
        let both = |data: &[u8], r: Report| {
            assert_eq!(report(data), Some(r.clone()), "{data:02X?}");
            assert_eq!(report(&encode(data)), Some(r.clone()), "{data:02X?} with FCS");
            // `ipkiss -c`: two bytes that say nothing
            if data.len() == 4 {
                assert_eq!(report(&[data, &[0x11, 0x22]].concat()), Some(r), "{data:02X?} -c");
            }
        };
        both(&[0x80, 0x07, 0, 96], Report::BaudRate(9600));
        both(&[0x00, 0x07, 0, 12], Report::BaudRate(1200));
        both(&[0x40, 0x07, 0, 0, 0, 0x09, 0x60, 0], Report::BaudRate(614_400));
        both(&[0x00, 0x0C, 0, 117], Report::Reset { version: Some("1.17".into()) });
        both(&[0x00, 0x0C, 0, 0], Report::Reset { version: None });
        both(&[0x81, 0x00, 0, 117], Report::Version("1.17".into()));
        both(&[0x80, 0x07, 0, 0], Report::Other);
        both(&[0x81, 0x00, 0, 0], Report::Other);
        both(&[0x00, 0x01, 0, 250], Report::Other);
        let text = [&[0x81, 0x00][..], b"IPKISS 1.05 Jan 10 1998"].concat();
        both(&text, Report::Version("IPKISS 1.05 Jan 10 1998".into()));
    }

    #[test]
    fn a_frame_is_no_report() {
        assert_eq!(report(&encode(&frame())), None);
        assert_eq!(report(&frame()), None);
        // the short header FlexNet nodes agree on
        let short = [0x00, 0x07, 0x92, 0x24, 0x21, 0x86, 0x13, 0x01];
        assert_eq!(report(&encode(&short)), None);
        for n in 0..4 {
            assert_eq!(report(&[0; 3][..n.min(3)]), None);
        }
    }

    #[test]
    fn parameters_go_out_at_the_start_every_minute_and_after_a_reset() {
        let t0 = Instant::now();
        let mut m = Master::new(IpkissParams { full_duplex: true, ..Default::default() });
        assert_eq!(m.wait(t0), Duration::ZERO);
        let all = [
            command(TX_DELAY, 250),
            command(PERSISTENCE, 63),
            command(SLOT_TIME, 100),
            command(TX_TAIL, 30),
            command(FULL_DUPLEX, 1),
            command(DAMA, 0),
            command(ASK | BAUD_RATE, 0),
            command(ASK | VERSION, 0),
        ];
        assert_eq!(m.due(t0), all);
        assert!(m.due(t0).is_empty());
        assert_eq!(m.wait(t0 + REPEAT / 2), REPEAT / 2);
        let t1 = t0 + REPEAT;
        assert_eq!(m.due(t1), all);
        // a TNC that does nothing but report resets does not get them all the time
        let reset = command(WAS_RESET, 117);
        assert!(m.take_report(&reset, t1));
        assert!(m.due(t1).is_empty());
        assert_eq!(m.due(t1 + AFTER_RESET), all);
        let t2 = t1 + REPEAT / 2;
        assert!(m.take_report(&reset, t2));
        assert_eq!(m.due(t2), all);
        // another address
        m.restart();
        assert_eq!(m.due(t2), all);
    }

    #[test]
    fn a_dama_master_has_the_channel() {
        let now = Instant::now();
        let mut m = Master::new(IpkissParams::default());
        let on = [command(PERSISTENCE, 255), command(SLOT_TIME, 0)];
        assert_eq!(m.set_dama(true), on);
        // and it stays so when the parameters go out again
        assert_eq!(m.due(now)[1..3], on);
        assert_eq!(m.set_dama(false), [command(PERSISTENCE, 63), command(SLOT_TIME, 100)]);
    }

    #[test]
    fn the_fcs_is_looked_at_if_the_tnc_has_one() {
        let mut bad = encode(&frame());
        *bad.last_mut().unwrap() ^= 1;
        let with = Master::new(IpkissParams::default());
        let without = Master::new(IpkissParams { crc: false, ..Default::default() });
        assert_eq!(with.decode(&bad), Err(Discard::BadFcs));
        assert_eq!(without.decode(&bad), Ok(&frame()[..]));
        for m in [&with, &without] {
            assert_eq!(m.decode(&encode(&frame())), Ok(&frame()[..]));
            assert_eq!(m.decode(&bad[..9]), Err(Discard::TooShort));
        }
    }

    #[test]
    fn names_id_and_restart() {
        let p = IpkissParams { host: " TNC4.example ".into(), ..Default::default() };
        assert_eq!(p.radio_name(), "IPKISS TNC4.example");
        let named = IpkissParams { name: " 70 cm ".into(), ..p.clone() };
        assert_eq!((named.radio_name(), named.radio_id()), ("IPKISS 70 cm".into(), p.radio_id()));
        assert!(!p.needs_restart(&named));
        assert_eq!(p.radio_id(), "IPKISS:tnc4.example");
        assert!(!p.needs_restart(&IpkissParams { ax25: "O 3".into(), ..p.clone() }));
        for new in [
            IpkissParams { host: "x".into(), ..p.clone() },
            IpkissParams { axip: true, ..p.clone() },
            IpkissParams { crc: false, ..p.clone() },
            IpkissParams { tx_delay: 1, ..p.clone() },
        ] {
            assert!(p.needs_restart(&new));
        }
    }

    fn next(rx: &Receiver<DeviceEvent>) -> DeviceEvent {
        rx.recv_timeout(Duration::from_secs(5)).expect("event")
    }

    /// The device over UDP, with a TNC played by a socket.
    #[test]
    fn a_tnc_on_the_network() {
        let tnc = UdpSocket::bind((Ipv4Addr::LOCALHOST, free_port())).unwrap();
        tnc.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let get = || {
            let mut buf = [0; 512];
            loop {
                match tnc.recv(&mut buf) {
                    // (a signal, on Linux)
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    n => return buf[..n.expect("a packet")].to_vec(),
                }
            }
        };
        let params = IpkissParams {
            host: "127.0.0.1".into(),
            remote_port: tnc.local_addr().unwrap().port(),
            local_port: free_port(),
            ..Default::default()
        };
        let to = (Ipv4Addr::LOCALHOST, params.local_port);
        let (tx, rx) = mpsc::channel();
        let all = Master::new(params.clone()).due(Instant::now());
        let mut d = IpkissDevice::open(params, EventSink::from_fn(move |e| tx.send(e).is_ok()));
        let ready = |text: &str| DeviceEvent::Status {
            status: DeviceStatus::Ready,
            detail: Detail::Text(text.into()),
        };
        while next(&rx) != ready("") {}
        for p in &all {
            assert_eq!(get(), *p);
        }
        // a frame each way
        assert!(d.send(vec![frame()]));
        assert_eq!(get(), encode(&frame()));
        tnc.send_to(&encode(&frame()), to).unwrap();
        assert_eq!(next(&rx), DeviceEvent::Frame(frame()));
        // what it reports is shown, once
        for _ in 0..2 {
            tnc.send_to(&command(ASK | BAUD_RATE, 96), to).unwrap();
        }
        assert_eq!(next(&rx), ready("9600 Bd"));
        tnc.send_to(&command(ASK | VERSION, 105), to).unwrap();
        assert_eq!(next(&rx), ready("TNC 1.05, 9600 Bd"));
        // DAMA, then a reset
        d.set_dama(true);
        assert_eq!([get(), get()], [command(PERSISTENCE, 255), command(SLOT_TIME, 0)]);
        tnc.send_to(&command(WAS_RESET, 105), to).unwrap();
        assert_eq!(get(), all[0]);
        d.close();
        assert_eq!(next(&rx), DeviceEvent::Closed);
    }
}
