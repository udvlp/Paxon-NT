//! As much of the D-Bus protocol as a notification needs: the addresses of the session bus,
//! messages written and read. Without input and output.

use std::path::PathBuf;

/// The types of a message.
pub const CALL: u8 = 1;
pub const REPLY: u8 = 2;
pub const SIGNAL: u8 = 4;
/// A message that is longer is none the program waits for.
const MAX_MESSAGE: usize = 1 << 20;

/// Where the bus listens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    Path(PathBuf),
    /// A name in Linux's abstract namespace.
    Abstract(Vec<u8>),
}

/// The unix sockets in `DBUS_SESSION_BUS_ADDRESS`, in their order.
pub fn addresses(text: &str) -> Vec<Address> {
    let mut found = Vec::new();
    for keys in text.split(';').filter_map(|a| a.strip_prefix("unix:")) {
        for (key, value) in keys.split(',').filter_map(|k| k.split_once('=')) {
            let Some(value) = unescape(value) else { continue };
            match key {
                "path" => {
                    found.extend(String::from_utf8(value).ok().map(|p| Address::Path(p.into())))
                }
                "abstract" => found.push(Address::Abstract(value)),
                _ => {}
            }
        }
    }
    found
}

/// A value of an address: `%xx` for the bytes that are not written as they are.
fn unescape(value: &str) -> Option<Vec<u8>> {
    let mut bytes = value.bytes();
    let mut out = Vec::new();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let digit = |b: Option<u8>| (b? as char).to_digit(16);
            out.push((digit(bytes.next())? * 16 + digit(bytes.next())?) as u8);
        } else {
            out.push(b);
        }
    }
    Some(out)
}

/// Writes values as D-Bus lays them out (little endian).
#[derive(Default)]
pub struct Writer(Vec<u8>);

impl Writer {
    fn align(&mut self, n: usize) {
        self.0.resize(self.0.len().next_multiple_of(n), 0);
    }

    pub fn u32(&mut self, v: u32) {
        self.align(4);
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    pub fn str(&mut self, s: &str) {
        // (a string holds no NUL)
        let s = s.replace('\0', " ");
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
        self.0.push(0);
    }

    fn signature(&mut self, s: &str) {
        self.0.push(s.len() as u8);
        self.0.extend_from_slice(s.as_bytes());
        self.0.push(0);
    }

    /// An array of elements aligned to `align`, written by `elements`.
    pub fn array(&mut self, align: usize, elements: impl FnOnce(&mut Writer)) {
        self.u32(0);
        let length_at = self.0.len() - 4;
        self.align(align);
        let start = self.0.len();
        elements(self);
        let len = (self.0.len() - start) as u32;
        self.0[length_at..length_at + 4].copy_from_slice(&len.to_le_bytes());
    }

    /// An entry of an `a{sv}` whose value is a string.
    pub fn string_entry(&mut self, key: &str, value: &str) {
        self.align(8);
        self.str(key);
        self.signature("s");
        self.str(value);
    }

    pub fn into_body(self) -> Vec<u8> {
        self.0
    }
}

/// A method and whose it is.
#[derive(Clone, Copy)]
pub struct Method<'a> {
    pub destination: &'a str,
    pub path: &'a str,
    pub interface: &'a str,
    pub member: &'a str,
}

/// The message that calls `method` with `body`, laid out as `signature` says.
pub fn call(serial: u32, method: Method, signature: &str, body: &[u8]) -> Vec<u8> {
    let mut w = Writer(vec![b'l', CALL, 0, 1]);
    w.u32(body.len() as u32);
    w.u32(serial);
    w.array(8, |w| {
        let mut field = |code: u8, kind: &str, value: &str| {
            w.align(8);
            w.0.push(code);
            w.signature(kind);
            if kind == "g" { w.signature(value) } else { w.str(value) }
        };
        field(1, "o", method.path);
        field(2, "s", method.interface);
        field(3, "s", method.member);
        field(6, "s", method.destination);
        if !signature.is_empty() {
            field(8, "g", signature);
        }
    });
    w.align(8);
    w.0.extend_from_slice(body);
    w.0
}

/// Reads values as D-Bus lays them out; None: it is not what was expected.
pub struct Reader<'a> {
    data: &'a [u8],
    at: usize,
    little: bool,
}

impl<'a> Reader<'a> {
    fn align(&mut self, n: usize) {
        self.at = self.at.next_multiple_of(n);
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let part = self.data.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(part)
    }

    pub fn u32(&mut self) -> Option<u32> {
        self.align(4);
        let b: [u8; 4] = self.take(4)?.try_into().ok()?;
        Some(if self.little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }

    pub fn str(&mut self) -> Option<&'a str> {
        let n = self.u32()? as usize;
        let s = self.take(n)?;
        self.take(1)?;
        std::str::from_utf8(s).ok()
    }

    fn signature(&mut self) -> Option<&'a str> {
        let n = usize::from(self.take(1)?[0]);
        let s = self.take(n)?;
        self.take(1)?;
        std::str::from_utf8(s).ok()
    }

    /// An array of strings.
    pub fn strings(&mut self) -> Option<Vec<&'a str>> {
        let n = self.u32()? as usize;
        let end = self.at.checked_add(n)?;
        let mut found = Vec::new();
        while self.at < end {
            found.push(self.str()?);
        }
        Some(found)
    }
}

/// A message received, as far as the program looks at it.
#[derive(Debug, PartialEq, Eq)]
pub struct Message {
    pub kind: u8,
    /// The serial of the call it answers.
    pub reply_to: Option<u32>,
    pub interface: String,
    pub member: String,
    pub little: bool,
    pub body: Vec<u8>,
}

impl Message {
    pub fn reader(&self) -> Reader<'_> {
        Reader { data: &self.body, at: 0, little: self.little }
    }
}

/// Takes the first message out of `buf`; `Ok(None)`: it has not arrived completely; `Err`:
/// what arrives is no D-Bus.
pub fn message(buf: &mut Vec<u8>) -> Result<Option<Message>, ()> {
    let Some(&[order, kind, _, version]) = buf.first_chunk() else { return Ok(None) };
    if !matches!(order, b'l' | b'B') || version != 1 {
        return Err(());
    }
    if buf.len() < 16 {
        return Ok(None);
    }
    let little = order == b'l';
    let mut r = Reader { data: buf, at: 4, little };
    let (Some(body), Some(_serial), Some(fields)) = (r.u32(), r.u32(), r.u32()) else {
        return Err(());
    };
    let (body, fields) = (body as usize, fields as usize);
    if body > MAX_MESSAGE || fields > MAX_MESSAGE {
        return Err(());
    }
    let start = (16 + fields).next_multiple_of(8);
    if buf.len() < start + body {
        return Ok(None);
    }
    let whole: Vec<u8> = buf.drain(..start + body).collect();
    let mut m = Message {
        kind,
        reply_to: None,
        interface: String::new(),
        member: String::new(),
        little,
        body: whole[start..].to_vec(),
    };
    let mut r = Reader { data: &whole[..16 + fields], at: 16, little };
    while r.at < 16 + fields {
        // (a field the program does not know ends the reading: those it needs are strings
        // and numbers, as every field of the protocol is)
        if read_field(&mut r, &mut m).is_none() {
            break;
        }
    }
    Ok(Some(m))
}

fn read_field(r: &mut Reader, m: &mut Message) -> Option<()> {
    r.align(8);
    let code = r.take(1)?[0];
    match r.signature()? {
        "u" => {
            let v = r.u32()?;
            if code == 5 {
                m.reply_to = Some(v);
            }
        }
        "s" | "o" => {
            let v = r.str()?;
            match code {
                2 => m.interface = v.to_string(),
                3 => m.member = v.to_string(),
                _ => {}
            }
        }
        "g" => {
            r.signature()?;
        }
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_of_the_bus() {
        let path = |p: &str| Address::Path(p.into());
        assert_eq!(addresses("unix:path=/run/user/1000/bus"), [path("/run/user/1000/bus")]);
        assert_eq!(
            addresses("tcp:host=x,port=1;unix:abstract=/tmp/d%2dx,guid=12;unix:path=/a%20b"),
            [Address::Abstract(b"/tmp/d-x".to_vec()), path("/a b")]
        );
        assert_eq!(addresses("unix:path=/a%2"), []);
        assert_eq!(addresses(""), []);
    }

    /// `Hello` as the reference implementation sends it, but for the order of the fields.
    #[test]
    fn a_call_byte_by_byte() {
        let hello = Method { destination: "a.b", path: "/", interface: "a.b", member: "Hi" };
        let mut want = b"l\x01\x00\x01\x00\x00\x00\x00\x07\x00\x00\x00\x3C\x00\x00\x00".to_vec();
        want.extend(b"\x01\x01o\x00\x01\x00\x00\x00/\x00\x00\x00\x00\x00\x00\x00");
        want.extend(b"\x02\x01s\x00\x03\x00\x00\x00a.b\x00\x00\x00\x00\x00");
        want.extend(b"\x03\x01s\x00\x02\x00\x00\x00Hi\x00\x00\x00\x00\x00\x00");
        want.extend(b"\x06\x01s\x00\x03\x00\x00\x00a.b\x00\x00\x00\x00\x00");
        assert_eq!(call(7, hello, "", &[]), want);
    }

    #[test]
    fn messages_there_and_back() {
        let mut w = Writer::default();
        w.str("Paxon");
        w.u32(5);
        w.array(4, |w| {
            w.str("default");
            w.str("Grüße");
        });
        w.array(8, |w| w.string_entry("desktop-entry", "app"));
        let body = w.into_body();
        let m = Method { destination: "d", path: "/p", interface: "i", member: "Notify" };
        let sent = call(9, m, "suasa{sv}", &body);
        let mut buf = [&sent[..], &sent[..20]].concat();
        // in pieces: nothing before the last byte
        assert_eq!(message(&mut sent[..sent.len() - 1].to_vec()), Ok(None));
        let got = message(&mut buf).unwrap().unwrap();
        assert_eq!(buf, &sent[..20]);
        assert_eq!((got.kind, &got.interface[..], &got.member[..]), (CALL, "i", "Notify"));
        assert_eq!(got.body, body);
        let mut r = got.reader();
        assert_eq!((r.str(), r.u32()), (Some("Paxon"), Some(5)));
        assert_eq!(r.strings(), Some(vec!["default", "Grüße"]));

        assert_eq!(message(&mut b"HTTP/1.1 400 no such thing".to_vec()), Err(()));
        let mut long = sent;
        long[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(message(&mut long), Err(()));
        assert_eq!(message(&mut Vec::new()), Ok(None));
    }

    /// The answer to a call and a signal, as the bus sends them.
    #[test]
    fn a_reply_and_a_signal() {
        let mut reply = b"l\x02\x01\x01\x04\x00\x00\x00\x02\x00\x00\x00\x0F\x00\x00\x00".to_vec();
        reply.extend(b"\x05\x01u\x00\x09\x00\x00\x00\x08\x01g\x00\x01u\x00\x00");
        reply.extend(42u32.to_le_bytes());
        let m = message(&mut reply).unwrap().unwrap();
        assert_eq!((m.kind, m.reply_to, m.reader().u32()), (REPLY, Some(9), Some(42)));
        let clicked = Method { destination: "d", path: "/p", interface: "i", member: "Clicked" };
        let mut signal = call(1, clicked, "u", &7u32.to_le_bytes());
        signal[1] = SIGNAL;
        let m = message(&mut signal).unwrap().unwrap();
        assert_eq!((m.kind, &m.member[..], m.reader().u32()), (SIGNAL, "Clicked", Some(7)));
    }

    /// Damaged messages are read without a panic.
    #[test]
    fn damaged_messages() {
        let m = Method { destination: "d", path: "/p", interface: "i", member: "Notify" };
        let sent = call(9, m, "s", b"\x02\x00\x00\x00ab\x00");
        for i in 0..sent.len() {
            for bit in 0..8 {
                let mut bad = sent.clone();
                bad[i] ^= 1 << bit;
                if let Ok(Some(m)) = message(&mut bad) {
                    let mut r = m.reader();
                    let _ = (r.strings(), r.str(), r.u32());
                }
            }
        }
    }
}
