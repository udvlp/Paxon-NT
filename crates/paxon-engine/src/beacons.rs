//! The beacons of the settings: the files they quote and those written as lines of PaxNet.
//!
//! `%(name)` quotes the first line of a file in the folder `Beacons` beside the settings, which
//! another program writes there, the weather perhaps. Only this folder: the sysop of PaxNet can
//! change beacons over the air, and what they quote everybody reads.

use portable::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use config::{BeaconSettings, Config, DeviceKind};

/// The folder in that of the settings.
const FOLDER: &str = "Beacons";
/// So much of a file is read; a beacon has less.
const MOST: u64 = 1024;

/// Where the file `name` of a beacon is, with the folder of the settings.
pub fn path(data: &Path, name: &str) -> PathBuf {
    data.join(FOLDER).join(name)
}

/// The first line of `file`, without the blanks around it: UTF-8, else code page 1252. Err: it
/// cannot be read, or its first line is empty.
pub fn first_line(file: &Path) -> io::Result<String> {
    // (a pipe nobody writes to would hold up the core)
    if !portable::fs::metadata(file)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no file"));
    }
    let mut bytes = Vec::new();
    File::open(file)?.take(MOST).read_to_end(&mut bytes)?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let line = bytes.split(|b| matches!(b, b'\r' | b'\n')).next().unwrap_or_default().trim_ascii();
    if line.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "its first line is empty"));
    }
    Ok(pxtext::decode_utf8_or_ansi(line))
}

/// A beacon written as a line of PaxNet (`minutes port destination [digipeaters] :text`), the
/// port by its number in the settings `c`. None: the line is none, or names no port.
pub fn of_line(c: &Config, line: &str) -> Option<BeaconSettings> {
    let ports = crate::check::ports(c);
    paxcore::beacon_of_line(line, |n| {
        let port = ports.iter().find(|p| p.number == n && p.info.is_some());
        port.map(|p| p.name.clone())
    })
}

/// Puts the beacons written as lines of PaxNet (all there were before 4.0.4057) into the list of
/// the settings; one that cannot be read stays. Whether there were any.
pub fn take_lines(c: &mut Config) -> bool {
    let mut taken = Vec::new();
    for i in 0..c.devices.len() {
        let DeviceKind::Node(n) = &mut c.devices[i].kind else { continue };
        let lines = std::mem::take(&mut n.beacons);
        let mut left = Vec::new();
        for l in lines {
            match of_line(c, &l) {
                Some(b) => taken.push(b),
                None => left.push(l),
            }
        }
        if let DeviceKind::Node(n) = &mut c.devices[i].kind {
            n.beacons = left;
        }
    }
    let any = !taken.is_empty();
    c.beacons.append(&mut taken);
    any
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_line_of_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path(), "wx.txt");
        assert!(first_line(&file).is_err());
        portable::fs::create_dir(file.parent().unwrap()).unwrap();
        for (bytes, line) in [
            (&b"12 \xB0C, Wind NW\r\nsecond"[..], Some("12 \u{b0}C, Wind NW")),
            ("\u{feff} 7 °C ".as_bytes(), Some("7 °C")),
            (b"", None),
            (b"\nsecond", None),
        ] {
            portable::fs::write(&file, bytes).unwrap();
            assert_eq!(first_line(&file).ok().as_deref(), line);
        }
        // a line that never ends
        portable::fs::write(&file, vec![b'x'; 100_000]).unwrap();
        assert_eq!(first_line(&file).unwrap().len(), MOST as usize);
        assert!(first_line(file.parent().unwrap()).is_err(), "a folder");
    }

    #[test]
    fn lines_of_before() {
        let text = r#"
            version = 1
            [[beacons]]
            call = "DG1FAZ"
            text = "own"
            [[devices]]
            type = "kiss"
            port = "COM3"
            [[devices]]
            type = "axudp"
            host = "db0abc.example"
            name = "DB0ABC"
            [[devices]]
            type = "node"
            call = "DB0XYZ"
            port_numbers = ["5 AXUDP10093 DB0ABC"]
            beacons = ["30 5 qst db0abc :PaxNet: 100%% %T", "10 * QST :all", "10 7 QST :x", "nonsense"]
        "#;
        let mut c = Config::from_toml(text).unwrap();
        assert!(take_lines(&mut c));
        let beacon = |channel: &str, destination: &str, text: &str, minutes| BeaconSettings {
            channel: channel.into(),
            destination: destination.into(),
            text: text.into(),
            minutes,
            ..BeaconSettings::default()
        };
        let own = BeaconSettings { call: "DG1FAZ".into(), ..beacon("*", "BEACON", "own", 30) };
        let node = beacon("AXUDP10093 DB0ABC", "QST DB0ABC", "PaxNet: 100%% %T", 30);
        assert_eq!(c.beacons, [own, node, beacon("*", "QST", "all", 10)]);
        assert_eq!(c.running_paxnet().unwrap().beacons, ["10 7 QST :x", "nonsense"]);
        assert!(!take_lines(&mut c));
        // and they are read again as they are written
        let again = Config::from_toml(&c.settings_toml().unwrap()).unwrap();
        assert_eq!(again.beacons, c.beacons);
    }
}
