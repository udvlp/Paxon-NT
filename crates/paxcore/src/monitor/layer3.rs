//! What frames of other protocols than text carry (their PID): its name, and the messages of
//! NET/ROM and FlexNet nodes as a line to read. The notation is that of the headers of the
//! monitor, the same in every language. NET/ROM as in "The NET/ROM Protocol" (Software 2000).

use ax25::{Callsign, PID_TEXT};

const PID_FLEXNET: u8 = 0xCE;
const PID_NETROM: u8 = 0xCF;

/// The protocol of a PID as the monitor names it, "$C5" for one without a name.
pub fn pid_name(pid: u8) -> String {
    let name = match pid {
        0x01 => "X.25",
        0x06 | 0x07 => "TCP/IP",
        0x08 => "SEGMENT",
        0xC3 => "TEXNET",
        0xC4 => "LQP",
        0xCA | 0xCB => "APPLETALK",
        0xCC => "IP",
        0xCD => "ARP",
        PID_FLEXNET => "FLEXNET",
        PID_NETROM => "NET/ROM",
        _ => return format!("${pid:02X}"),
    };
    name.to_string()
}

/// The content `info` of a frame of a node (`ui`: of a UI frame) to read; `binary`: binary
/// data of its user too. None: another protocol, or not as the protocol has it.
pub fn describe(pid: u8, ui: bool, info: &[u8], binary: bool) -> Option<Vec<u8>> {
    match pid {
        PID_NETROM if ui => nodes(info),
        PID_NETROM => netrom(info, binary),
        PID_FLEXNET => flexnet(info),
        _ => None,
    }
}

/// A callsign as AX.25 has it in an address: 7 bytes, the characters shifted.
fn shifted_call(s: &[u8]) -> Option<String> {
    let (ssid, call) = s.get(..7)?.split_last()?;
    if call.iter().any(|b| b & 1 != 0) {
        return None;
    }
    let call: String = call.iter().map(|b| char::from(b >> 1)).collect();
    let call = Callsign::parse(&format!("{}-{}", call.trim_end(), (ssid >> 1) & 0x0F))?;
    Some(call.to_string())
}

/// The name of a node: 6 characters, filled up with blanks.
fn alias(s: &[u8]) -> Option<String> {
    let s = s.get(..6)?;
    let text = s.iter().all(|b| (0x20..0x7F).contains(b) || *b == 0);
    text.then(|| s.iter().filter(|b| **b != 0).map(|b| char::from(*b)).collect::<String>())
        .map(|s| s.trim().to_string())
}

/// "ALIAS:CALL", the call alone for a node without a name.
fn node(alias: &str, call: &str) -> String {
    if alias.is_empty() { call.to_string() } else { format!("{alias}:{call}") }
}

/// A routing broadcast: the name of the node, then a line for each node it knows with the best
/// neighbour and the quality.
fn nodes(info: &[u8]) -> Option<Vec<u8>> {
    let entries = info.strip_prefix(&[0xFF])?;
    let mut text = format!("NODES {}", alias(entries)?);
    for e in entries[6..].as_chunks::<21>().0 {
        let (dest, name, via) = (shifted_call(e)?, alias(&e[7..])?, shifted_call(&e[13..])?);
        text.push_str(&format!("\r{} via {via} {}", node(&name, &dest), e[20]));
    }
    Some(text.into_bytes())
}

/// A frame between two nodes: from where to where, and what the circuit does.
fn netrom(info: &[u8], binary: bool) -> Option<Vec<u8>> {
    if let Some(info) = info.strip_prefix(&[0xFF]) {
        return routes(info);
    }
    let (src, dest) = (shifted_call(info)?, shifted_call(info.get(7..)?)?);
    let &[ttl, index, id, tx, rx, op, ref data @ ..] = info.get(14..)? else { return None };
    let circuit = format!("{index:02X}/{id:02X}");
    let mut text = format!("{src} > {dest} TTL{ttl} ");
    let mut user: &[u8] = &[];
    match op & 0x0F {
        // IP between nodes has no circuit
        0 if (index, id) == (0x0C, 0x0C) => text.push_str(&format!("IP BIN{}", data.len())),
        1 => {
            text.push_str(&format!("CONN {circuit}"));
            if let Some((window, rest)) = data.split_first() {
                text.push_str(&format!(" W{window}"));
                if let Some(call) = shifted_call(rest) {
                    text.push_str(&format!(" {call}"));
                    if let Some(at) = rest.get(7..).and_then(shifted_call) {
                        text.push_str(&format!("@{at}"));
                    }
                }
            }
        }
        2 if op & 0x80 != 0 => text.push_str(&format!("CONN REFUSED {circuit}")),
        2 => {
            text.push_str(&format!("CONN ACK {circuit} {tx:02X}/{rx:02X}"));
            if let Some(window) = data.first() {
                text.push_str(&format!(" W{window}"));
            }
        }
        3 => text.push_str(&format!("DISC {circuit}")),
        4 => text.push_str(&format!("DISC ACK {circuit}")),
        5 => {
            text.push_str(&format!("INFO {circuit} S{tx} R{rx}"));
            user = data;
        }
        6 => text.push_str(&format!("INFO ACK {circuit} R{rx}")),
        _ => return None,
    }
    if matches!(op & 0x0F, 5 | 6) {
        for (flag, name) in [(0x80, " CHOKE"), (0x40, " NAK"), (0x20, " MORE")] {
            if op & flag != 0 {
                text.push_str(name);
            }
        }
    }
    let mut text = text.into_bytes();
    if !user.is_empty() {
        if !binary && super::looks_binary(PID_TEXT, user) {
            text.extend(format!(" BIN{}", user.len()).into_bytes());
        } else {
            text.push(b'\r');
            text.extend(user);
        }
    }
    Some(text)
}

/// Routing information of INP3: a line for each node with the hops and the time to it.
fn routes(mut info: &[u8]) -> Option<Vec<u8>> {
    let mut text = String::from("ROUTES");
    while !info.is_empty() {
        let call = shifted_call(info)?;
        let (&[hops, high, low], mut rest) = info.get(7..)?.split_first_chunk()?;
        let mut name = String::new();
        // options: length with itself, type, data; 0 ends them
        loop {
            let (&len, _) = rest.split_first()?;
            if len == 0 {
                break;
            }
            let (option, after) = rest.split_at_checked(usize::from(len))?;
            if option.get(1)? == &0 {
                let letters = option[2..].iter().filter(|b| b.is_ascii_graphic());
                name = letters.map(|b| char::from(*b)).collect();
            }
            rest = after;
        }
        info = &rest[1..];
        let time = match u16::from_be_bytes([high, low]) {
            60_000.. => "-".to_string(),
            t => format!("{}.{:02}s", t / 100, t % 100),
        };
        text.push_str(&format!("\r{} H{hops} {time}", node(&name, &call)));
    }
    Some(text.into_bytes())
}

/// A message between FlexNet nodes: lines of ASCII, shown as they are but for the list of
/// destinations, whose entries follow each other without a mark.
fn flexnet(info: &[u8]) -> Option<Vec<u8>> {
    let line = info.strip_suffix(b"\r").unwrap_or(info);
    if line.is_empty() || !line.iter().all(|b| (0x20..0x7F).contains(b) || *b == b'\r') {
        return None;
    }
    let list = line.strip_prefix(b"3").and_then(destinations);
    Some(list.map_or_else(|| line.to_vec(), |l| format!("3 {l}").into_bytes()))
}

/// The entries of a list of destinations: the call with 6 characters, its first and its last
/// SSID (a character each from '0' on), the time to it and a blank.
fn destinations(mut s: &[u8]) -> Option<String> {
    let mut list = Vec::new();
    while !s.is_empty() {
        let (head, rest) = s.split_at_checked(8)?;
        let call = std::str::from_utf8(&head[..6]).ok()?.trim_end();
        Callsign::parse(call).filter(|_| !call.contains('-'))?;
        let ssid = |b: u8| b.checked_sub(b'0').filter(|n| *n < 16);
        let (first, last) = (ssid(head[6])?, ssid(head[7])?);
        let end = rest.iter().position(|b| *b == b' ').unwrap_or(rest.len());
        let time = std::str::from_utf8(&rest[..end]).ok()?;
        if time.is_empty() || !time.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        list.push(if first == last {
            format!("{call}-{first} {time}")
        } else {
            format!("{call}-{first}..{last} {time}")
        });
        s = rest.get(end + 1..).unwrap_or_default();
    }
    (!list.is_empty()).then(|| list.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(s: &str, ssid: u8) -> Vec<u8> {
        let mut v: Vec<u8> = format!("{s:<6}").bytes().map(|b| b << 1).collect();
        v.push(0x60 | ssid << 1);
        v
    }

    fn text(pid: u8, ui: bool, info: &[u8]) -> Option<String> {
        describe(pid, ui, info, false).map(|t| String::from_utf8(t).unwrap())
    }

    /// A frame from DB0AAA-1 to DB0BBB with the circuit 01/02.
    fn circuit(op: u8, tx: u8, rx: u8, data: &[u8]) -> Option<String> {
        let mut f = [call("DB0AAA", 1), call("DB0BBB", 0)].concat();
        f.extend([7, 1, 2, tx, rx, op]);
        f.extend(data);
        text(PID_NETROM, false, &f)
    }

    #[test]
    fn names() {
        assert_eq!([0xCF, 0xCE, 0xCC, 0xC5].map(pid_name), ["NET/ROM", "FLEXNET", "IP", "$C5"]);
    }

    #[test]
    fn netrom_circuits() {
        let line = |s: &str| Some(format!("DB0AAA-1 > DB0BBB TTL7 {s}"));
        let user = [vec![4], call("DG1FAZ", 0), call("DB0AAA", 1)].concat();
        assert_eq!(circuit(1, 0, 0, &user), line("CONN 01/02 W4 DG1FAZ@DB0AAA-1"));
        assert_eq!(circuit(2, 0x1A, 5, &[4]), line("CONN ACK 01/02 1A/05 W4"));
        assert_eq!(circuit(0x82, 0, 0, &[]), line("CONN REFUSED 01/02"));
        assert_eq!(circuit(3, 0, 0, &[]), line("DISC 01/02"));
        assert_eq!(circuit(4, 0, 0, &[]), line("DISC ACK 01/02"));
        assert_eq!(circuit(5, 8, 9, b"Hallo\r"), line("INFO 01/02 S8 R9\rHallo\r"));
        assert_eq!(circuit(0x25, 8, 9, &[0, 1, 2]), line("INFO 01/02 S8 R9 MORE BIN3"));
        assert_eq!(circuit(0xC6, 0, 9, &[]), line("INFO ACK 01/02 R9 CHOKE NAK"));
        // not of a circuit, cut off, no callsigns
        assert_eq!(circuit(9, 0, 0, &[]), None);
        assert_eq!(text(PID_NETROM, false, &call("DB0AAA", 1)), None);
        assert_eq!(text(PID_NETROM, false, &[0xFF; 30]), None);
        assert_eq!(text(PID_NETROM, false, &[]), None);
    }

    #[test]
    fn netrom_nodes() {
        let mut f = b"\xFFAAANOD".to_vec();
        assert_eq!(text(PID_NETROM, true, &f).unwrap(), "NODES AAANOD");
        f.extend([call("DB0BBB", 2), b"BBB   ".to_vec(), call("DB0CCC", 0), vec![192]].concat());
        f.extend([call("DB0DDD", 0), b"      ".to_vec(), call("DB0AAA", 1), vec![9]].concat());
        assert_eq!(
            text(PID_NETROM, true, &f).unwrap(),
            "NODES AAANOD\rBBB:DB0BBB-2 via DB0CCC 192\rDB0DDD via DB0AAA-1 9"
        );
        assert_eq!(text(PID_NETROM, true, b"\xFFabc"), None);
        assert_eq!(text(PID_NETROM, true, b"Hallo"), None);
    }

    #[test]
    fn inp3_routes() {
        let rif = |s: &[u8]| text(PID_NETROM, false, &[b"\xFF", s].concat());
        let near = [call("DB0BBB", 2), vec![1, 0, 120, 5, 0], b"BBB".to_vec(), vec![0]].concat();
        let lost = [call("DB0CCC", 0), vec![30, 0xEA, 0x60, 3, 9, 1, 0]].concat();
        assert_eq!(
            rif(&[near.clone(), lost].concat()).unwrap(),
            "ROUTES\rBBB:DB0BBB-2 H1 1.20s\rDB0CCC H30 -"
        );
        for n in 1..near.len() {
            assert_eq!(rif(&near[..n]), None, "{n}");
        }
        // an option of a length that cannot be
        assert_eq!(rif(&[call("DB0BBB", 2), vec![1, 0, 120, 1, 0]].concat()), None);
    }

    #[test]
    fn flexnet_messages() {
        let flex = |s: &[u8]| text(PID_FLEXNET, false, s);
        assert_eq!(
            flex(b"3DB0AAA0812 DB0B  33140 DB0CCC0?7 \r").unwrap(),
            "3 DB0AAA-0..8 12, DB0B-3 140, DB0CCC-0..15 7"
        );
        // anything else as it is, an entry cut at the end of the frame too
        for s in ["3+", "3-", "10", "2      ", "3DB0AAA0812 DB0B"] {
            assert_eq!(flex(format!("{s}\r").as_bytes()).unwrap(), s);
        }
        assert_eq!(flex(b""), None);
        assert_eq!(flex(&[0x31, 0x80]), None);
    }

    /// Whatever comes, nothing panics.
    #[test]
    fn cut_and_random_frames() {
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        for n in 0..20_000 {
            let mut f = [call("DB0AAA", 1), call("DB0BBB", 0)].concat();
            f.extend((0..n % 60).map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 32) as u8
            }));
            for (pid, ui) in [(PID_NETROM, false), (PID_NETROM, true), (PID_FLEXNET, false)] {
                describe(pid, ui, &f, true);
                describe(pid, ui, &f[14.min(f.len())..], true);
            }
        }
    }
}
