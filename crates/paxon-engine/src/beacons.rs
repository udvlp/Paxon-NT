//! The files PaxNet's beacons quote (`%(name)`): the first line of a file in the folder
//! `Beacons` beside the settings, which another program writes there, the weather perhaps. Only
//! this folder: the sysop can change the beacons over the air, and what they quote everybody
//! reads.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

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
    if !std::fs::metadata(file)?.is_file() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_line_of_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path(), "wx.txt");
        assert!(first_line(&file).is_err());
        std::fs::create_dir(file.parent().unwrap()).unwrap();
        for (bytes, line) in [
            (&b"12 \xB0C, Wind NW\r\nsecond"[..], Some("12 \u{b0}C, Wind NW")),
            ("\u{feff} 7 °C ".as_bytes(), Some("7 °C")),
            (b"", None),
            (b"\nsecond", None),
        ] {
            std::fs::write(&file, bytes).unwrap();
            assert_eq!(first_line(&file).ok().as_deref(), line);
        }
        // a line that never ends
        std::fs::write(&file, vec![b'x'; 100_000]).unwrap();
        assert_eq!(first_line(&file).unwrap().len(), MOST as usize);
        assert!(first_line(file.parent().unwrap()).is_err(), "a folder");
    }
}
