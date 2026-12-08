//! Reader for .reg export files as regedit writes them: "Windows Registry Editor Version 5.00"
//! in UTF-16LE with BOM (also accepted as UTF-8), or the older ANSI "REGEDIT4".

use std::fmt;

use crate::reg::{RegKey, RegValue, utf16_le};

/// The keys of a .reg file in file order, each with its full path and values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegFile {
    pub keys: Vec<(String, Vec<(String, RegValue)>)>,
}

/// The branch of the earlier Paxon (Delphi) below the hive.
pub const PAXON_KEY: &str = r"Software\Ulf Haueisen\Paxon";

/// What makes a .reg file unreadable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// The first line is no known header.
    Header(String),
    /// A key line without its closing bracket (the line after '[').
    KeyLine(String),
    /// A value name without '=' after it.
    MissingEquals(String),
    UnterminatedString,
    /// The text after "dword:".
    Dword(String),
    /// The type in "hex(…)".
    HexType(String),
    MissingHexColon,
    /// A byte of hex data.
    HexByte(String),
    /// Value data of no known kind (the rest of the line).
    ValueData(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Header(h) => write!(f, "not a .reg file (header \"{h}\")"),
            ParseError::KeyLine(l) => write!(f, "bad key line [{l}"),
            ParseError::MissingEquals(n) => write!(f, "missing '=' after value \"{n}\""),
            ParseError::UnterminatedString => f.write_str("unterminated string"),
            ParseError::Dword(l) => write!(f, "bad dword \"{l}\""),
            ParseError::HexType(t) => write!(f, "bad type hex({t})"),
            ParseError::MissingHexColon => f.write_str("missing ':' after hex"),
            ParseError::HexByte(t) => write!(f, "bad hex byte \"{t}\""),
            ParseError::ValueData(l) => write!(f, "unknown value data \"{l}\""),
        }
    }
}

impl std::error::Error for ParseError {}

impl RegFile {
    pub fn parse(bytes: &[u8]) -> Result<RegFile, ParseError> {
        let text = decode(bytes);
        Parser::new(&text).parse()
    }

    /// The Paxon branch (…\Software\Ulf Haueisen\Paxon) as a tree. If the file holds it under
    /// several roots, the one under HKEY_CURRENT_USER wins.
    pub fn paxon_branch(&self) -> Option<RegKey> {
        let needle = format!("\\{}", PAXON_KEY.to_ascii_lowercase());
        let mut roots: Vec<String> = Vec::new();
        for (path, _) in &self.keys {
            let lower = path.to_ascii_lowercase();
            if let Some(i) = lower.find(&needle) {
                let end = i + needle.len();
                if (lower.len() == end || lower.as_bytes()[end] == b'\\')
                    && !roots.iter().any(|r| r.eq_ignore_ascii_case(&path[..end]))
                {
                    roots.push(path[..end].to_string());
                }
            }
        }
        let hkcu = format!("HKEY_CURRENT_USER\\{PAXON_KEY}");
        let root = roots.iter().find(|r| r.eq_ignore_ascii_case(&hkcu)).or(roots.first())?.clone();
        let mut tree = RegKey::default();
        for (path, values) in &self.keys {
            let Some(rest) = strip_prefix_ci(path, &root) else {
                continue;
            };
            if !(rest.is_empty() || rest.starts_with('\\')) {
                continue;
            }
            let key = tree.key_mut(rest);
            for (name, value) in values {
                key.set_value(name, value.clone());
            }
        }
        Some(tree)
    }
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len()
        && s.is_char_boundary(prefix.len())
        && s[..prefix.len()].eq_ignore_ascii_case(prefix)
    {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

/// Text of the file: UTF-16LE with BOM, UTF-8 (with or without BOM), else Windows-1252.
fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16_le(rest);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(bytes).0.into_owned(),
    }
}

/// UTF-16LE (version 5) or ANSI (REGEDIT4) bytes of a hex(1), hex(2) or hex(7) value.
fn bytes_to_string(bytes: &[u8], ansi: bool) -> String {
    if ansi {
        encoding_rs::WINDOWS_1252.decode_without_bom_handling(bytes).0.into_owned()
    } else {
        utf16_le(bytes)
    }
}

fn strip_nuls(mut s: String) -> String {
    while s.ends_with('\0') {
        s.pop();
    }
    s
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    ansi: bool,
}

impl Parser {
    fn new(text: &str) -> Parser {
        Parser { chars: text.chars().collect(), pos: 0, ansi: false }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn skip_to_eol(&mut self) {
        while let Some(c) = self.peek() {
            if c == '\n' || c == '\r' {
                break;
            }
            self.pos += 1;
        }
    }

    fn read_line(&mut self) -> String {
        let start = self.pos;
        self.skip_to_eol();
        self.chars[start..self.pos].iter().collect()
    }

    fn rest_starts_with(&self, s: &str) -> bool {
        let n = s.chars().count();
        self.pos + n <= self.chars.len()
            && self.chars[self.pos..self.pos + n]
                .iter()
                .copied()
                .map(|c| c.to_ascii_lowercase())
                .eq(s.chars())
    }

    fn parse(mut self) -> Result<RegFile, ParseError> {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
        let header = self.read_line();
        match header.trim() {
            "Windows Registry Editor Version 5.00" => {}
            "REGEDIT4" => self.ansi = true,
            other => return Err(ParseError::Header(other.to_string())),
        }
        let mut file = RegFile::default();
        // None after a [-key] (deleted key): its values are skipped
        let mut current: Option<usize> = None;
        loop {
            while matches!(self.peek(), Some(c) if c.is_whitespace()) {
                self.pos += 1;
            }
            let Some(c) = self.peek() else { break };
            match c {
                ';' => self.skip_to_eol(),
                '[' => {
                    self.pos += 1;
                    let line = self.read_line();
                    let path = line
                        .trim_end()
                        .strip_suffix(']')
                        .ok_or_else(|| ParseError::KeyLine(line.clone()))?;
                    if path.starts_with('-') {
                        current = None;
                    } else {
                        file.keys.push((path.to_string(), Vec::new()));
                        current = Some(file.keys.len() - 1);
                    }
                }
                '"' | '@' => {
                    let name = if c == '@' {
                        self.pos += 1;
                        String::new()
                    } else {
                        self.pos += 1;
                        self.quoted()?
                    };
                    while matches!(self.peek(), Some(' ' | '\t')) {
                        self.pos += 1;
                    }
                    if self.peek() != Some('=') {
                        return Err(ParseError::MissingEquals(name));
                    }
                    self.pos += 1;
                    if let (Some(value), Some(k)) = (self.value()?, current) {
                        let values = &mut file.keys[k].1;
                        match values.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(&name)) {
                            Some(slot) => slot.1 = value,
                            None => values.push((name, value)),
                        }
                    }
                }
                _ => self.skip_to_eol(),
            }
        }
        Ok(file)
    }

    /// A quoted string after its opening quote; \\ and \" are escaped, line breaks are kept.
    fn quoted(&mut self) -> Result<String, ParseError> {
        let mut s = String::new();
        loop {
            match self.peek() {
                None => return Err(ParseError::UnterminatedString),
                Some('"') => {
                    self.pos += 1;
                    return Ok(s);
                }
                Some('\\') => {
                    self.pos += 1;
                    match self.peek() {
                        Some(c) => {
                            s.push(c);
                            self.pos += 1;
                        }
                        None => return Err(ParseError::UnterminatedString),
                    }
                }
                Some(c) => {
                    s.push(c);
                    self.pos += 1;
                }
            }
        }
    }

    /// The data after '='; None for a deletion ("name"=-).
    fn value(&mut self) -> Result<Option<RegValue>, ParseError> {
        match self.peek() {
            Some('"') => {
                self.pos += 1;
                let s = self.quoted()?;
                self.skip_to_eol();
                Ok(Some(RegValue::Sz(s)))
            }
            Some('-') => {
                self.skip_to_eol();
                Ok(None)
            }
            _ if self.rest_starts_with("dword:") => {
                self.pos += 6;
                let line = self.read_line();
                let d = u32::from_str_radix(line.trim(), 16)
                    .map_err(|_| ParseError::Dword(line.clone()))?;
                Ok(Some(RegValue::Dword(d)))
            }
            _ if self.rest_starts_with("hex") => {
                self.pos += 3;
                let mut vtype = 3;
                if self.peek() == Some('(') {
                    self.pos += 1;
                    let start = self.pos;
                    while matches!(self.peek(), Some(c) if c != ')') {
                        self.pos += 1;
                    }
                    let t: String = self.chars[start..self.pos].iter().collect();
                    vtype = u32::from_str_radix(t.trim(), 16)
                        .map_err(|_| ParseError::HexType(t.clone()))?;
                    self.pos += 1;
                }
                if self.peek() != Some(':') {
                    return Err(ParseError::MissingHexColon);
                }
                self.pos += 1;
                let bytes = self.hex_bytes()?;
                Ok(Some(self.typed(vtype, bytes)))
            }
            _ => {
                let line = self.read_line();
                Err(ParseError::ValueData(line))
            }
        }
    }

    /// Comma-separated hex bytes; a backslash at the end of a line continues on the next.
    fn hex_bytes(&mut self) -> Result<Vec<u8>, ParseError> {
        let mut text = String::new();
        while let Some(c) = self.peek() {
            match c {
                '\\' => {
                    self.pos += 1;
                    while matches!(self.peek(), Some(c) if c.is_whitespace()) {
                        self.pos += 1;
                    }
                }
                '\r' | '\n' => break,
                _ => {
                    text.push(c);
                    self.pos += 1;
                }
            }
        }
        text.split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| u8::from_str_radix(t, 16).map_err(|_| ParseError::HexByte(t.to_string())))
            .collect()
    }

    fn typed(&self, vtype: u32, bytes: Vec<u8>) -> RegValue {
        match vtype {
            1 => RegValue::Sz(strip_nuls(bytes_to_string(&bytes, self.ansi))),
            2 => RegValue::ExpandSz(strip_nuls(bytes_to_string(&bytes, self.ansi))),
            3 => RegValue::Binary(bytes),
            4 if bytes.len() == 4 => {
                RegValue::Dword(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            }
            7 => {
                let s = strip_nuls(bytes_to_string(&bytes, self.ansi));
                RegValue::MultiSz(if s.is_empty() {
                    Vec::new()
                } else {
                    s.split('\0').map(String::from).collect()
                })
            }
            0xB if bytes.len() == 8 => {
                let mut b = [0u8; 8];
                b.copy_from_slice(&bytes);
                RegValue::Qword(u64::from_le_bytes(b))
            }
            _ => RegValue::Other(vtype, bytes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str) -> Vec<u8> {
        let mut b = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            b.extend_from_slice(&u.to_le_bytes());
        }
        b
    }

    const SAMPLE: &str = "Windows Registry Editor Version 5.00\r\n\
\r\n\
[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon]\r\n\
\"SplashScreen\"=\"0\"\r\n\
\"Channels\"=dword:0000000c\r\n\
@=\"default\"\r\n\
\"Path\"=\"C:\\\\Paxon \\\"x\\\"\"\r\n\
\r\n\
; a comment\r\n\
[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon\\Devices\\0]\r\n\
@=\"THostmodeSerialDevice\"\r\n\
\"Init\"=hex:45,53,43,20,40,4b,00,4a,48,4f,53,54,31,\\\r\n\
  00\r\n\
\"Exp\"=hex(2):25,00,41,00,25,00,00,00\r\n\
\"Multi\"=hex(7):61,00,00,00,62,00,00,00,00,00\r\n\
\"Q\"=hex(b):01,00,00,00,00,00,00,00\r\n\
\"Gone\"=-\r\n\
\r\n\
[-HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon\\Old]\r\n\
\"Ignored\"=\"x\"\r\n\
\r\n\
[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon\\Texts\\00]\r\n\
\"Text\"=\"\rHallo %n...\r\"\r\n";

    #[test]
    fn parses_all_value_types() {
        let file = RegFile::parse(&utf16(SAMPLE)).unwrap();
        assert_eq!(file.keys.len(), 3);
        let root = file.paxon_branch().unwrap();
        assert_eq!(root.string("SplashScreen"), Some("0"));
        assert_eq!(root.dword("channels"), Some(12));
        assert_eq!(root.string(""), Some("default"));
        assert_eq!(root.string("Path"), Some("C:\\Paxon \"x\""));
        let dev = root.key("Devices\\0").unwrap();
        assert_eq!(dev.string(""), Some("THostmodeSerialDevice"));
        assert_eq!(dev.binary("Init"), Some(&b"ESC @K\0JHOST1\0"[..]));
        assert_eq!(dev.value("Exp"), Some(&RegValue::ExpandSz("%A%".into())));
        assert_eq!(dev.value("Multi"), Some(&RegValue::MultiSz(vec!["a".into(), "b".into()])));
        assert_eq!(dev.value("Q"), Some(&RegValue::Qword(1)));
        assert!(!dev.has_value("Gone"));
        assert!(root.key("Old").is_none());
        assert_eq!(root.key("Texts\\00").unwrap().string("Text"), Some("\rHallo %n...\r"));
    }

    #[test]
    fn accepts_utf8_and_regedit4() {
        let s = SAMPLE.replace("Windows Registry Editor Version 5.00", "REGEDIT4");
        let file = RegFile::parse(s.as_bytes()).unwrap();
        let root = file.paxon_branch().unwrap();
        assert_eq!(root.dword("Channels"), Some(12));
        // REGEDIT4: hex(2) holds ANSI bytes
        let s = "REGEDIT4\r\n[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon]\r\n\"E\"=hex(2):fc,25,00\r\n";
        let root = RegFile::parse(s.as_bytes()).unwrap().paxon_branch().unwrap();
        assert_eq!(root.value("E"), Some(&RegValue::ExpandSz("\u{fc}%".into())));
        assert!(RegFile::parse(b"hello").is_err());
    }

    #[test]
    fn prefers_hkcu_root() {
        let s = "Windows Registry Editor Version 5.00\n\n\
[HKEY_CURRENT_USER\\Software\\Classes\\VirtualStore\\MACHINE\\SOFTWARE\\Ulf Haueisen\\Paxon]\n\
\"A\"=\"virtual\"\n\n\
[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon]\n\
\"A\"=\"user\"\n\n\
[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\PaxonOther]\n\
\"A\"=\"other\"\n";
        let root = RegFile::parse(s.as_bytes()).unwrap().paxon_branch().unwrap();
        assert_eq!(root.string("A"), Some("user"));
        assert!(root.subkeys.is_empty());
    }
}
