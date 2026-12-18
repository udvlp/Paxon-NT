//! Sound schemes (`*.pxs`) of the sounds page: an INI file with the section "Paxon Sound
//! Scheme", one key per event (its ID with two digits), the value `signal,"file"` as
//! [`comma_text`] writes it (signal 1 = wave, 2 = PC speaker, otherwise silence). The files are
//! stored relative to the scheme where possible, so that a scheme moves with its sounds; an
//! older scheme holds only the file name of a wave. The announcements are not part of a scheme.
//!
//! Paths are handled as on Windows: a drive is `X:` or `\\server\share`, `\` and `/` separate
//! folders, names are compared without case.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use config::Signal;

/// The section of a scheme.
pub const SECTION: &str = "Paxon Sound Scheme";

/// The separator of the paths the program uses.
const SEP: char = std::path::MAIN_SEPARATOR;

/// The sound of an event in a scheme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemeSound {
    /// Wave, PC speaker or silence.
    pub signal: Signal,
    /// Absolute after reading; empty for none.
    pub wav_file: String,
}

fn is_sep(c: char) -> bool {
    c == '\\' || c == '/'
}

fn same_name(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.to_lowercase() == b.to_lowercase() } else { a == b }
}

/// The drive of a path: `X:`, `\\server\share`, or empty.
fn drive(path: &str) -> &str {
    let b = path.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        return &path[..2];
    }
    if b.len() >= 2 && is_sep(b[0] as char) && is_sep(b[1] as char) {
        // up to the separator after the share
        let mut seps = 0;
        for (i, c) in path.char_indices().skip(2) {
            if is_sep(c) {
                seps += 1;
                if seps == 2 {
                    return &path[..i];
                }
            }
        }
        return path;
    }
    ""
}

/// The folders of a path without its drive.
fn parts(path: &str) -> Vec<&str> {
    path[drive(path).len()..].split(is_sep).filter(|p| !p.is_empty()).collect()
}

/// An absolute path with `.` and `..` resolved, the program's separators.
fn expand(path: &str) -> String {
    let d = drive(path);
    let rooted = path[d.len()..].starts_with(is_sep);
    let mut out: Vec<&str> = Vec::new();
    for p in parts(path) {
        match p {
            "." => {}
            ".." => {
                out.pop();
            }
            p => out.push(p),
        }
    }
    let mut s = d.replace(['\\', '/'], &SEP.to_string());
    if rooted || !d.is_empty() {
        s.push(SEP);
    }
    s.push_str(&out.join(&SEP.to_string()));
    s
}

/// The folder of a file with a separator at its end.
fn folder_of(path: &str) -> String {
    match path.rfind(is_sep) {
        Some(i) => path[..=i].to_string(),
        None => drive(path).to_string(),
    }
}

/// A name from a scheme in `folder` as a full path.
pub fn scheme_file_name(name: &str, folder: &str) -> String {
    let full = if !drive(name).is_empty() {
        name.to_string()
    } else if name.starts_with(is_sep) {
        format!("{}{name}", drive(folder))
    } else {
        let mut f = folder.to_string();
        if !f.is_empty() && !f.ends_with(is_sep) {
            f.push(SEP);
        }
        f + name
    };
    expand(&full)
}

/// `dest` relative to `folder`, the folder of the scheme; unchanged on another drive.
pub fn relative_path(folder: &str, dest: &str) -> String {
    if !same_name(drive(folder), drive(dest)) {
        return dest.to_string();
    }
    let base = parts(folder);
    let mut dest_parts = parts(dest);
    let Some(file) = dest_parts.pop() else {
        return dest.to_string();
    };
    let common = base.iter().zip(&dest_parts).take_while(|(a, b)| same_name(a, b)).count();
    let mut s = "..\\".repeat(base.len() - common);
    for p in &dest_parts[common..] {
        s.push_str(p);
        s.push('\\');
    }
    s.push_str(file);
    s
}

/// Items separated by commas: an item with a blank, a control character, a quote or a comma
/// in quotes, the quotes doubled.
pub fn comma_text(items: &[&str]) -> String {
    items
        .iter()
        .map(|s| {
            if s.chars().any(|c| c <= ' ' || c == '"' || c == ',') {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// The items of [`comma_text`]; blanks outside quotes separate items as well.
pub fn delimited_text(s: &str) -> Vec<String> {
    let c: Vec<char> = s.chars().collect();
    let blank = |ch: char| ('\u{1}'..=' ').contains(&ch);
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() && blank(c[i]) {
        i += 1;
    }
    while i < c.len() {
        let mut item = String::new();
        if c[i] == '"' {
            // a quoted item, "" inside for a quote
            i += 1;
            while i < c.len() {
                if c[i] == '"' {
                    if i + 1 < c.len() && c[i + 1] == '"' {
                        item.push('"');
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                item.push(c[i]);
                i += 1;
            }
        } else {
            while i < c.len() && c[i] > ' ' && c[i] != ',' {
                item.push(c[i]);
                i += 1;
            }
        }
        out.push(item);
        while i < c.len() && blank(c[i]) {
            i += 1;
        }
        if i < c.len() && c[i] == ',' {
            if i + 1 == c.len() {
                out.push(String::new());
            }
            i += 1;
            while i < c.len() && blank(c[i]) {
                i += 1;
            }
        }
    }
    out
}

/// The section's name if `line` is a section header.
fn section_name(line: &str) -> Option<&str> {
    let t = line.trim();
    t.strip_prefix('[').and_then(|t| t.strip_suffix(']')).map(str::trim)
}

/// Every key of the section with its value (the first of each), as Windows reads INI files.
fn section_values(text: &str) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    let mut inside = false;
    let mut seen = false;
    for line in text.lines() {
        if let Some(name) = section_name(line) {
            if inside {
                // GetPrivateProfileString takes the first section of the name
                break;
            }
            inside = name.eq_ignore_ascii_case(SECTION) && !seen;
            seen |= inside;
            continue;
        }
        if !inside || line.trim_start().starts_with(';') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let mut v = v.trim();
        // GetPrivateProfileString drops quotes around the whole value
        if v.len() >= 2
            && (v.starts_with('"') && v.ends_with('"') || v.starts_with('\'') && v.ends_with('\''))
        {
            v = &v[1..v.len() - 1];
        }
        values.entry(k.trim().to_ascii_uppercase()).or_insert_with(|| v.to_string());
    }
    values
}

/// The sounds of a scheme in `text`, read from the folder `folder`: per event ID present with a
/// value. An event without one is not set by the scheme (see [`apply`]).
pub fn parse(text: &str, folder: &str) -> BTreeMap<u8, SchemeSound> {
    let mut out = BTreeMap::new();
    for (k, v) in section_values(text) {
        let Some(id) = (k.len() == 2).then(|| k.parse::<u8>().ok()).flatten() else { continue };
        let s = v.trim();
        if s.is_empty() {
            continue;
        }
        let b = s.as_bytes();
        let sound = if b[0].is_ascii_digit() && b.get(1) == Some(&b',') {
            let mut l = delimited_text(s);
            while l.len() < 2 {
                l.push(String::new());
            }
            let signal = match l[0].as_str() {
                "1" => Signal::Wave,
                "2" => Signal::PcSpeaker,
                _ => Signal::Silence,
            };
            let wav_file =
                if l[1].is_empty() { String::new() } else { scheme_file_name(&l[1], folder) };
            SchemeSound { signal, wav_file }
        } else {
            // an old scheme: only the wave
            SchemeSound { signal: Signal::Wave, wav_file: scheme_file_name(s, folder) }
        };
        out.insert(id, sound);
    }
    out
}

/// What loading a scheme does to an event: with a sound in the scheme
/// it is checked and takes it, without one it is unchecked and silent (its file stays).
pub fn apply(
    checked: &mut bool,
    signal: &mut Signal,
    wav: &mut String,
    sound: Option<&SchemeSound>,
) {
    match sound {
        Some(s) => {
            *signal = s.signal;
            wav.clone_from(&s.wav_file);
            *checked = true;
        }
        None => {
            *checked = false;
            *signal = Signal::Silence;
        }
    }
}

/// Reads the scheme `path` (ANSI or UTF-8).
pub fn read(path: &Path) -> io::Result<BTreeMap<u8, SchemeSound>> {
    let bytes = std::fs::read(path)?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let text = services::text::decode_utf8_or_ansi(bytes);
    Ok(parse(&text, &folder_of(&path.to_string_lossy())))
}

/// The scheme's lines for the sounds (in this order) as saved into the folder `folder`; a bare
/// file name is one of the default sounds in `default_dir`.
pub fn lines(sounds: &[(u8, SchemeSound)], folder: &str, default_dir: &Path) -> Vec<String> {
    sounds
        .iter()
        .map(|(id, s)| {
            let signal = match s.signal {
                Signal::Wave => "1",
                Signal::PcSpeaker => "2",
                _ => "0",
            };
            let mut wav = s.wav_file.clone();
            if !wav.is_empty() && drive(&wav).is_empty() && !wav.contains(is_sep) {
                wav = default_dir.join(&wav).to_string_lossy().into_owned();
            }
            if !wav.is_empty() {
                wav = relative_path(folder, &wav);
            }
            format!("{id:02}={}", comma_text(&[signal, &wav]))
        })
        .collect()
}

/// `existing` with the section replaced by `lines` (the section comes anew at the end, other
/// sections stay).
pub fn render(existing: &str, lines: &[String]) -> String {
    let mut out = String::new();
    let mut inside = false;
    for line in existing.lines() {
        if let Some(name) = section_name(line) {
            inside = name.eq_ignore_ascii_case(SECTION);
        }
        if !inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push('[');
    out.push_str(SECTION);
    out.push_str("]\n");
    for l in lines {
        out.push_str(l);
        out.push('\n');
    }
    out
}

/// Saves the sounds as the scheme `path`, in ANSI if the text allows it (the earlier Paxon
/// (Delphi) reads only ANSI), otherwise in UTF-8.
pub fn write(path: &Path, sounds: &[(u8, SchemeSound)], default_dir: &Path) -> io::Result<()> {
    let existing = std::fs::read(path)
        .map(|b| services::text::decode_utf8_or_ansi(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b)))
        .unwrap_or_default();
    let folder = folder_of(&path.to_string_lossy());
    let text = render(&existing, &lines(sounds, &folder, default_dir));
    // to_ansi gives a byte per character, '?' for one Windows-1252 does not have
    let ansi = services::text::to_ansi(&text);
    let bytes = if ansi.iter().zip(text.chars()).all(|(&b, c)| b != b'?' || c == '?') {
        ansi
    } else {
        text.into_bytes()
    };
    std::fs::write(path, bytes)
}

/// The name of a sound event in the settings, in the language set.
pub fn event_name(event: services::sounds::SoundEvent) -> &'static str {
    use i18n::{sound_names as N, tr};
    use services::sounds::SoundEvent::*;
    match event {
        Connecting => tr!(N::SEN_CONNECTING),
        ConnectedOut => tr!(N::SEN_CONNECTED_OUT),
        ConnectedIn => tr!(N::SEN_CONNECTED_IN),
        Disconnecting => tr!(N::SEN_DISCONNECTING),
        Disconnected => tr!(N::SEN_DISCONNECTED),
        LinkFailure => tr!(N::SEN_LINKFAILURE),
        Ring => tr!(N::SEN_RING),
        RxActive => tr!(N::SEN_RX_ACTIVE),
        RxInactive => tr!(N::SEN_RX_INACTIVE),
        Tx => tr!(N::SEN_TX),
        TransferStart => tr!(N::SEN_TRANSFER_START),
        TransferSuccess => tr!(N::SEN_TRANSFER_SUCCESS),
        TransferCancel => tr!(N::SEN_TRANSFER_CANCEL),
        TransferError => tr!(N::SEN_TRANSFER_ERROR),
        PgpValid => tr!(N::SEN_PGP_VALID),
        PgpUnknown => tr!(N::SEN_PGP_UNKNOWN),
        PgpWrong => tr!(N::SEN_PGP_WRONG),
        ChannelSwitch => tr!(N::SEN_CHANNELSWITCH),
        ProgramStart => tr!(N::SEN_PROGRAMSTART),
        ProgramEnd => tr!(N::SEN_PROGRAMEND),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delphi_string_lists() {
        assert_eq!(comma_text(&["1", r"Default\Paxon Ring.wav"]), r#"1,"Default\Paxon Ring.wav""#);
        assert_eq!(comma_text(&["0", ""]), "0,");
        assert_eq!(comma_text(&["1", r#"a"b.wav"#]), r#"1,"a""b.wav""#);
        assert_eq!(delimited_text("0,"), ["0", ""]);
        assert_eq!(
            delimited_text(r#"1,"Default\Paxon Ring.wav""#),
            ["1", r"Default\Paxon Ring.wav"]
        );
        assert_eq!(delimited_text(r#"1,"a""b.wav""#), ["1", r#"a"b.wav"#]);
        // unquoted blanks separate
        assert_eq!(delimited_text("1,a b.wav"), ["1", "a", "b.wav"]);
        assert_eq!(delimited_text("2"), ["2"]);
    }

    #[test]
    fn relative_paths_as_extract_relative_path() {
        let f = r"C:\Users\x\Paxon\Sound\";
        assert_eq!(relative_path(f, r"C:\Users\x\Paxon\Sound\Default\a.wav"), r"Default\a.wav");
        // names in other case are the same only on Windows (`same_name`)
        let other_case = r"c:\users\X\paxon\sound\a.wav";
        let expected = if cfg!(windows) { "a.wav" } else { other_case };
        assert_eq!(relative_path(f, other_case), expected);
        assert_eq!(relative_path(f, r"C:\Users\x\Klang\a.wav"), r"..\..\Klang\a.wav");
        assert_eq!(relative_path(f, r"D:\Klang\a.wav"), r"D:\Klang\a.wav");
        assert_eq!(relative_path(f, r"\\server\share\a.wav"), r"\\server\share\a.wav");
        assert_eq!(drive(r"\\server\share\a.wav"), r"\\server\share");
    }

    #[test]
    fn scheme_file_names_as_delphi() {
        let f = r"C:\Paxon\Sound\";
        let s = |p: &str| p.replace('\\', &SEP.to_string());
        assert_eq!(scheme_file_name(r"Default\a.wav", f), s(r"C:\Paxon\Sound\Default\a.wav"));
        assert_eq!(scheme_file_name(r"..\Klang\a.wav", f), s(r"C:\Paxon\Klang\a.wav"));
        assert_eq!(scheme_file_name(r"\Klang\a.wav", f), s(r"C:\Klang\a.wav"));
        assert_eq!(scheme_file_name(r"D:\Klang\.\a.wav", f), s(r"D:\Klang\a.wav"));
    }

    /// A scheme in ANSI with CR LF: relative and absolute paths, an old entry
    /// with only the file, an empty one, a quoted value, keys in other case.
    #[test]
    fn reads_a_delphi_scheme() {
        let dir = std::env::temp_dir().join(format!("paxon-scheme-{}-delphi", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Mein Schema.pxs");
        let text = b"[Other]\r\n01=2,\r\n[Paxon Sound Scheme]\r\n00=0,\r\n01=1,\"Default\\Paxon Connected (outgoing).wav\"\r\n02=1,\"D:\\Kl\xe4nge\\Klingel.wav\"\r\n03=2,\r\n04=..\\alt.wav\r\n05=\r\n06=1,\"\\Sounds\\x.wav\"\r\n";
        std::fs::write(&path, text).unwrap();
        let m = read(&path).unwrap();
        let folder = dir.to_string_lossy().into_owned();
        let f = |rel: &str| expand(&format!("{folder}{SEP}{rel}"));
        assert_eq!(m[&0], SchemeSound { signal: Signal::Silence, wav_file: String::new() });
        assert_eq!(
            m[&1],
            SchemeSound {
                signal: Signal::Wave,
                wav_file: f(r"Default\Paxon Connected (outgoing).wav")
            }
        );
        assert_eq!(
            m[&2],
            SchemeSound { signal: Signal::Wave, wav_file: expand(r"D:\Klänge\Klingel.wav") }
        );
        assert_eq!(m[&3], SchemeSound { signal: Signal::PcSpeaker, wav_file: String::new() });
        assert_eq!(m[&4], SchemeSound { signal: Signal::Wave, wav_file: f(r"..\alt.wav") });
        assert!(!m.contains_key(&5));
        assert_eq!(m[&6].wav_file, expand(&format!("{}\\Sounds\\x.wav", drive(&folder))));
        assert_eq!(m.len(), 6);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn written_schemes_read_back() {
        let dir = std::env::temp_dir().join(format!("paxon-scheme-{}-round", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let default = dir.join("Default");
        std::fs::create_dir_all(&default).unwrap();
        let path = dir.join("Test.pxs");
        // an old section and another one in the file: the section is written anew
        std::fs::write(&path, "[Paxon Sound Scheme]\n09=1,alt.wav\n[Notiz]\nx=y\n").unwrap();
        let other = if cfg!(windows) {
            r"Q:\Klänge\Glocke.wav".to_string()
        } else {
            "/klang/Glocke.wav".into()
        };
        let sounds = vec![
            (1, SchemeSound { signal: Signal::Wave, wav_file: "Paxon Ring.wav".into() }),
            (
                2,
                SchemeSound {
                    signal: Signal::Wave,
                    wav_file: dir.join("Eigene").join("a b.wav").to_string_lossy().into(),
                },
            ),
            (3, SchemeSound { signal: Signal::PcSpeaker, wav_file: String::new() }),
            (4, SchemeSound { signal: Signal::Silence, wav_file: String::new() }),
            (5, SchemeSound { signal: Signal::Wave, wav_file: other.clone() }),
        ];
        write(&path, &sounds, &default).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let text = services::text::decode_utf8_or_ansi(&bytes);
        assert!(text.contains("[Notiz]\nx=y\n"), "{text}");
        assert!(text.contains("01=1,\"Default\\Paxon Ring.wav\"\n"), "{text}");
        assert!(text.contains("02=1,\"Eigene\\a b.wav\"\n"), "{text}");
        assert!(text.contains("03=2,\n04=0,\n"), "{text}");
        assert!(!text.contains("09="), "{text}");
        if cfg!(windows) {
            // ANSI where the text allows it
            assert!(bytes.windows(2).any(|w| w == b"\xe4n"), "{text}");
        }
        let m = read(&path).unwrap();
        assert_eq!(m.len(), 5);
        assert_eq!(m[&1].wav_file, default.join("Paxon Ring.wav").to_string_lossy());
        assert_eq!(m[&2], sounds[1].1);
        assert_eq!(m[&3], sounds[2].1);
        assert_eq!(m[&4], sounds[3].1);
        assert_eq!(m[&5].wav_file, other);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn supplied_schemes_parse() {
        for (name, bytes) in services::sounds::DEFAULT_SCHEMES {
            let m = parse(&String::from_utf8_lossy(bytes), r"C:\Sound\");
            assert_eq!(m.len(), 20, "{name}");
        }
        let m =
            parse(&String::from_utf8_lossy(services::sounds::DEFAULT_SCHEMES[1].1), r"C:\Sound\");
        assert_eq!(
            m[&6].wav_file,
            r"C:\Sound\Default\Paxon Ring.wav".replace('\\', &SEP.to_string())
        );
    }
}
