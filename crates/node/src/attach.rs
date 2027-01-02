//! ATTACH: a port as the sysop types it, `port kind place [options] [name]`, in the manner of
//! (X)NET.

/// The devices the sysop may add and take away: those a line describes. The others need more
/// settings, or something at the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachKind {
    Axudp,
    Axip,
    Ipkiss,
    Sixpack,
    Kiss,
    Srp,
    Tnc7multi,
    Pr430,
    Aatis,
    Direwolf,
    Agwpe,
}

impl AttachKind {
    const ALL: [AttachKind; 11] = [
        AttachKind::Axudp,
        AttachKind::Axip,
        AttachKind::Ipkiss,
        AttachKind::Sixpack,
        AttachKind::Kiss,
        AttachKind::Srp,
        AttachKind::Tnc7multi,
        AttachKind::Pr430,
        AttachKind::Aatis,
        AttachKind::Direwolf,
        AttachKind::Agwpe,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AttachKind::Axudp => "AXUDP",
            AttachKind::Axip => "AXIP",
            AttachKind::Ipkiss => "IPKISS",
            AttachKind::Sixpack => "6PACK",
            AttachKind::Kiss => "KISS",
            AttachKind::Srp => "SRP",
            AttachKind::Tnc7multi => "TNC7MULTI",
            AttachKind::Pr430 => "PR430",
            AttachKind::Aatis => "AATIS",
            AttachKind::Direwolf => "DIREWOLF",
            AttachKind::Agwpe => "AGWPE",
        }
    }

    /// Whether it is on a serial port.
    pub fn is_serial(self) -> bool {
        matches!(
            self,
            AttachKind::Sixpack
                | AttachKind::Kiss
                | AttachKind::Srp
                | AttachKind::Tnc7multi
                | AttachKind::Pr430
        )
    }

    /// Whether it has the option with the letter, a number behind it.
    fn has(self, letter: u8) -> bool {
        use AttachKind::{Agwpe, Axudp, Direwolf, Ipkiss, Kiss, Sixpack, Srp, Tnc7multi};
        match letter {
            b'L' => matches!(self, Axudp | Ipkiss),
            b'D' => matches!(self, Axudp | Ipkiss | Direwolf | Agwpe),
            b'K' => matches!(self, Sixpack | Kiss | Srp | Direwolf | Agwpe),
            b'R' => self == Tnc7multi,
            _ => false,
        }
    }
}

/// The checksum between computer and TNC (KISS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checksum {
    None,
    Smack,
    Rmnc,
}

/// What is typed of a device. What is not stays as it is, with a new one as it is by default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attach {
    pub kind: AttachKind,
    /// Name or address of the other station or computer, the serial port; the modem on the USB,
    /// which may be left out
    pub place: String,
    /// The speed of the serial port, the mode of a modem on the USB
    pub baud: Option<u32>,
    /// `L`: the own UDP port
    pub local: Option<u32>,
    /// `D`: the UDP or TCP port there
    pub remote: Option<u32>,
    /// `K`: which of several radio ports there
    pub channel: Option<u32>,
    /// `R`: the speed on the air
    pub rate: Option<u32>,
    /// IPKISS over AXIP instead of AXUDP
    pub axip: Option<bool>,
    /// Whether an IPKISS TNC sends a checksum
    pub crc: Option<bool>,
    pub checksum: Option<Checksum>,
    pub name: Option<String>,
}

impl Attach {
    fn new(kind: AttachKind, place: String) -> Attach {
        Attach {
            kind,
            place,
            baud: None,
            local: None,
            remote: None,
            channel: None,
            rate: None,
            axip: None,
            crc: None,
            checksum: None,
            name: None,
        }
    }

    /// The words behind the number of the port.
    pub(crate) fn parse(words: &[&str]) -> Option<Attach> {
        let (kind, rest) = words.split_first()?;
        let kind = AttachKind::ALL.into_iter().find(|k| k.name().eq_ignore_ascii_case(kind))?;
        let (place, rest) = match rest.split_first() {
            // (AS296 or AS607, the second of a kind AS296(2))
            Some((w, rest)) if kind == AttachKind::Aatis && is_modem(w) => {
                (w.to_ascii_uppercase(), rest)
            }
            _ if kind == AttachKind::Aatis => (String::new(), rest),
            Some((w, rest)) => (place(kind, w)?, rest),
            None => return None,
        };
        let mut a = Attach::new(kind, place);
        let mut words = rest.iter();
        while let Some(word) = words.as_slice().first() {
            match a.option(word) {
                Some(taken) => taken.then(|| words.next())?,
                None => break,
            };
        }
        let name = words.as_slice().join(" ");
        let name: String = name.chars().filter(|c| !c.is_control()).collect();
        a.name = Some(name).filter(|n| !n.is_empty());
        // (over IP alone there are no UDP ports)
        let udp = a.local.is_some() || a.remote.is_some();
        if udp && a.kind == AttachKind::Ipkiss && a.axip.is_none() {
            a.axip = Some(false);
        }
        (!(udp && a.axip == Some(true))).then_some(a)
    }

    /// Takes the option `word`. None: it is none, the name begins. False: it cannot be.
    fn option(&mut self, word: &str) -> Option<bool> {
        let upper = word.to_ascii_uppercase();
        let (ipkiss, kiss) = (self.kind == AttachKind::Ipkiss, self.kind == AttachKind::Kiss);
        match upper.as_str() {
            "AXIP" if ipkiss => self.axip = Some(true),
            "CRC" if ipkiss => self.crc = Some(true),
            "NOCRC" if ipkiss => self.crc = Some(false),
            "SMACK" if kiss => self.checksum = Some(Checksum::Smack),
            "RMNC" if kiss => self.checksum = Some(Checksum::Rmnc),
            "NOCRC" if kiss => self.checksum = Some(Checksum::None),
            _ => return self.number(&upper),
        }
        Some(true)
    }

    /// An option that is a number, with a letter before it or not; else as [`Attach::option`].
    fn number(&mut self, word: &str) -> Option<bool> {
        let is_number = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
        let has_baud = self.kind == AttachKind::Aatis
            || self.kind.is_serial() && self.kind != AttachKind::Pr430;
        if is_number(word) {
            if !has_baud || self.baud.is_some() {
                return None;
            }
            self.baud = word.parse().ok();
            return Some(self.baud.is_some());
        }
        let letter = *word.as_bytes().first()?;
        let digits = word.get(1..).filter(|d| is_number(d))?;
        // (AXIP has no ports, and nobody calls a partner so)
        if self.kind == AttachKind::Axip && matches!(letter, b'L' | b'D') {
            return Some(false);
        }
        if !self.kind.has(letter) {
            return None;
        }
        let value = digits.parse().ok();
        let port = value.filter(|p| (1..=65535).contains(p));
        let (place, value) = match letter {
            b'L' => (&mut self.local, port),
            b'D' => (&mut self.remote, port),
            b'K' => (&mut self.channel, value),
            _ => (&mut self.rate, value),
        };
        *place = value;
        Some(place.is_some())
    }
}

/// Whether the word names an AATiS modem.
fn is_modem(word: &str) -> bool {
    let word = word.to_ascii_uppercase();
    let Some(rest) = word.strip_prefix("AS296").or(word.strip_prefix("AS607")) else {
        return false;
    };
    let number = rest.strip_prefix('(').and_then(|r| r.strip_suffix(')'));
    rest.is_empty() || number.is_some_and(|n| n.parse::<u8>().is_ok())
}

/// Where the device is: a serial port, or a computer by name or address.
fn place(kind: AttachKind, word: &str) -> Option<String> {
    if !word.chars().all(|c| c.is_ascii_graphic()) {
        return None;
    }
    if !kind.is_serial() {
        // (with a single colon it is a port, which goes with D)
        return (word.matches(':').count() != 1).then(|| word.into());
    }
    let upper = word.to_ascii_uppercase();
    let com = upper.strip_prefix("COM").is_some_and(|n| n.parse::<u16>().is_ok());
    if com {
        return Some(upper);
    }
    // (a serial port, not any file)
    let device = word.strip_prefix("/dev/").is_some_and(|d| !d.is_empty());
    (device && !word.split('/').any(|p| p == "..")).then(|| word.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Option<Attach> {
        Attach::parse(&line.split_whitespace().collect::<Vec<_>>())
    }

    fn plain(kind: AttachKind, place: &str) -> Attach {
        Attach::new(kind, place.into())
    }

    fn named(name: &str) -> Option<String> {
        Some(name.into())
    }

    #[test]
    fn devices_over_ip_as_they_are_typed() {
        use AttachKind::{Axip, Axudp, Ipkiss};
        let axudp = plain(Axudp, "192.0.2.1");
        assert_eq!(parse("axudp 192.0.2.1"), Some(axudp.clone()));
        let ports = Attach { local: Some(1234), remote: Some(2345), ..axudp.clone() };
        assert_eq!(parse("axudp 192.0.2.1 l1234 d2345"), Some(ports.clone()));
        let name = named("DB0ABC L 2");
        assert_eq!(parse("AXUDP 192.0.2.1 D2345 L1234 DB0ABC L 2"), Some(Attach { name, ..ports }));
        // callsigns are names, not ports
        let name = named("DL1ABC");
        assert_eq!(parse("axudp 192.0.2.1 DL1ABC"), Some(Attach { name, ..axudp.clone() }));
        let name = named("nocrc");
        assert_eq!(parse("axudp 192.0.2.1 nocrc"), Some(Attach { name, ..axudp }));
        assert_eq!(parse("axip node.example.org"), Some(plain(Axip, "node.example.org")));
        let tnc = plain(Ipkiss, "192.0.2.9");
        assert_eq!(parse("ipkiss 192.0.2.9"), Some(tnc.clone()));
        let over_ip = Attach { axip: Some(true), crc: Some(false), ..tnc.clone() };
        assert_eq!(parse("ipkiss 192.0.2.9 axip nocrc"), Some(over_ip));
        let udp = Attach { axip: Some(false), remote: Some(94), ..tnc };
        assert_eq!(parse("ipkiss 192.0.2.9 d94"), Some(udp));
    }

    #[test]
    fn devices_at_the_computer_as_they_are_typed() {
        use AttachKind::{Aatis, Agwpe, Direwolf, Kiss, Pr430, Sixpack, Srp, Tnc7multi};
        let tnc = Attach { baud: Some(38400), ..plain(Sixpack, "/dev/ttyUSB0") };
        assert_eq!(parse("6pack /dev/ttyUSB0 38400"), Some(tnc.clone()));
        let ring = Attach { channel: Some(2), name: named("2m K0ABC"), ..tnc };
        assert_eq!(parse("6pack /dev/ttyUSB0 38400 k2 2m K0ABC"), Some(ring));
        // (a second number is the name)
        let kiss = Attach { baud: Some(9600), name: named("144 MHz"), ..plain(Kiss, "COM3") };
        assert_eq!(parse("kiss com3 9600 144 MHz"), Some(kiss));
        let smack = Attach { checksum: Some(Checksum::Smack), ..plain(Kiss, "COM3") };
        assert_eq!(parse("kiss COM3 smack"), Some(smack));
        assert_eq!(parse("srp COM4 k1"), Some(Attach { channel: Some(1), ..plain(Srp, "COM4") }));
        let multi = Attach { rate: Some(19200), ..plain(Tnc7multi, "COM5") };
        assert_eq!(parse("tnc7multi com5 r19200"), Some(multi));
        let radio = Attach { name: named("K5"), ..plain(Pr430, "/dev/serial/by-id/usb-x") };
        assert_eq!(parse("pr430 /dev/serial/by-id/usb-x K5"), Some(radio));
        assert_eq!(parse("aatis"), Some(plain(Aatis, "")));
        let second = Attach { baud: Some(4800), ..plain(Aatis, "AS296(2)") };
        assert_eq!(parse("aatis as296(2) 4800"), Some(second));
        let any = Attach { baud: Some(1200), name: named("70cm"), ..plain(Aatis, "") };
        assert_eq!(parse("aatis 1200 70cm"), Some(any));
        let wolf = Attach { remote: Some(8002), channel: Some(1), ..plain(Direwolf, "localhost") };
        assert_eq!(parse("direwolf localhost d8002 k1"), Some(wolf));
        assert_eq!(parse("agwpe 192.0.2.5"), Some(plain(Agwpe, "192.0.2.5")));
    }

    #[test]
    fn what_is_no_device() {
        for wrong in [
            "",
            "axudp",
            "soundmodem x",
            "axudp 192.0.2.1:2345",
            "axudp 192.0.2.1 l0",
            "axudp 192.0.2.1 d65536",
            "axudp 192.0.2.1 d99999999999",
            "axip 192.0.2.1 l93",
            "ipkiss 192.0.2.1 axip d93",
            "kiss",
            "kiss ttyS0",
            "kiss /etc/passwd",
            "kiss /dev/",
            "kiss /dev/../etc/passwd",
            "6pack COM",
            "6pack COM3 99999999999",
            "direwolf localhost:8001",
        ] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }
}
