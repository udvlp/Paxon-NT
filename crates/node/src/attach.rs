//! ATTACH: a port over IP as the sysop types it, `port kind host [options] [name]`, in the manner
//! of (X)NET.

/// The devices the sysop may add and take away: those over IP, which need nothing at the
/// computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpKind {
    Axudp,
    Axip,
    Ipkiss,
}

impl IpKind {
    const ALL: [IpKind; 3] = [IpKind::Axudp, IpKind::Axip, IpKind::Ipkiss];

    pub fn name(self) -> &'static str {
        match self {
            IpKind::Axudp => "AXUDP",
            IpKind::Axip => "AXIP",
            IpKind::Ipkiss => "IPKISS",
        }
    }
}

/// What is typed of a device. What is not stays as it is, with a new one as it is by default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attach {
    pub kind: IpKind,
    /// Name or address of the other station
    pub host: String,
    /// `L`: the own UDP port
    pub local: Option<u32>,
    /// `D`: the UDP port of the other station
    pub remote: Option<u32>,
    /// IPKISS over AXIP instead of AXUDP
    pub axip: Option<bool>,
    /// Whether an IPKISS TNC sends a checksum
    pub crc: Option<bool>,
    pub name: Option<String>,
}

impl Attach {
    /// The words behind the number of the port.
    pub(crate) fn parse(words: &[&str]) -> Option<Attach> {
        let [kind, host, rest @ ..] = words else { return None };
        let kind = IpKind::ALL.into_iter().find(|k| k.name().eq_ignore_ascii_case(kind))?;
        // (with a single colon it is a UDP port, which goes with D)
        let host = host.to_string();
        if !host.chars().all(|c| c.is_ascii_graphic()) || host.matches(':').count() == 1 {
            return None;
        }
        let mut a =
            Attach { kind, host, local: None, remote: None, axip: None, crc: None, name: None };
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
        if udp && a.kind == IpKind::Ipkiss && a.axip.is_none() {
            a.axip = Some(false);
        }
        (!(udp && (a.kind == IpKind::Axip || a.axip == Some(true)))).then_some(a)
    }

    /// Takes the option `word`. None: it is none, the name begins. False: it cannot be.
    fn option(&mut self, word: &str) -> Option<bool> {
        let upper = word.to_ascii_uppercase();
        let ipkiss = self.kind == IpKind::Ipkiss;
        match upper.as_str() {
            "AXIP" if ipkiss => self.axip = Some(true),
            "CRC" if ipkiss => self.crc = Some(true),
            "NOCRC" if ipkiss => self.crc = Some(false),
            _ => {
                let place = match upper.as_bytes() {
                    [b'L', _, ..] => &mut self.local,
                    [b'D', _, ..] => &mut self.remote,
                    _ => return None,
                };
                let digits = &upper[1..];
                if !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                *place = digits.parse().ok().filter(|p| (1..=65535).contains(p));
                return Some(place.is_some());
            }
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Option<Attach> {
        Attach::parse(&line.split_whitespace().collect::<Vec<_>>())
    }

    fn plain(kind: IpKind, host: &str) -> Attach {
        let host = host.into();
        Attach { kind, host, local: None, remote: None, axip: None, crc: None, name: None }
    }

    #[test]
    fn devices_as_they_are_typed() {
        use IpKind::{Axip, Axudp, Ipkiss};
        let axudp = plain(Axudp, "192.0.2.1");
        assert_eq!(parse("axudp 192.0.2.1"), Some(axudp.clone()));
        let ports = Attach { local: Some(1234), remote: Some(2345), ..axudp.clone() };
        assert_eq!(parse("axudp 192.0.2.1 l1234 d2345"), Some(ports.clone()));
        let name = Some("DB0ABC L 2".to_string());
        assert_eq!(parse("AXUDP 192.0.2.1 D2345 L1234 DB0ABC L 2"), Some(Attach { name, ..ports }));
        // callsigns are names, not ports
        let name = Some("DL1ABC".to_string());
        assert_eq!(parse("axudp 192.0.2.1 DL1ABC"), Some(Attach { name, ..axudp.clone() }));
        let name = Some("nocrc".to_string());
        assert_eq!(parse("axudp 192.0.2.1 nocrc"), Some(Attach { name, ..axudp }));
        assert_eq!(parse("axip node.example.org"), Some(plain(Axip, "node.example.org")));
        let tnc = plain(Ipkiss, "192.0.2.9");
        assert_eq!(parse("ipkiss 192.0.2.9"), Some(tnc.clone()));
        let over_ip = Attach { axip: Some(true), crc: Some(false), ..tnc.clone() };
        assert_eq!(parse("ipkiss 192.0.2.9 axip nocrc"), Some(over_ip));
        let udp = Attach { axip: Some(false), remote: Some(94), ..tnc };
        assert_eq!(parse("ipkiss 192.0.2.9 d94"), Some(udp));
        for wrong in [
            "",
            "axudp",
            "kiss /dev/ttyS0",
            "axudp 192.0.2.1:2345",
            "axudp 192.0.2.1 l0",
            "axudp 192.0.2.1 d65536",
            "axudp 192.0.2.1 d99999999999",
            "axip 192.0.2.1 l93",
            "ipkiss 192.0.2.1 axip d93",
        ] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }
}
