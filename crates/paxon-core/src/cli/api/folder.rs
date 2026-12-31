//! The folder for files (`--files`): the only place files are sent from and put into.

use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

/// The largest file that is sent: more than a day at 1200 baud.
const LARGEST: u64 = 16 * 1024 * 1024;

#[derive(Debug)]
pub(super) struct Folder(PathBuf);

impl Folder {
    pub(super) fn open(path: &Path) -> Result<Folder, String> {
        let dir = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if !dir.is_dir() {
            return Err(format!("{} is no folder", path.display()));
        }
        Ok(Folder(dir))
    }

    /// The name and the content of the file `name` in the folder, or in one below it.
    pub(super) fn read(&self, name: &str) -> Result<(String, Vec<u8>), String> {
        let wrong = |e: &dyn std::fmt::Display| format!("{name}: {e}");
        // (links are followed first: what they lead to has to be in the folder as well)
        let path = fs::canonicalize(self.0.join(name)).map_err(|e| wrong(&e))?;
        if !path.starts_with(&self.0) {
            return Err(wrong(&"not in the folder for files"));
        }
        let about = fs::metadata(&path).map_err(|e| wrong(&e))?;
        if !about.is_file() {
            return Err(wrong(&"no file"));
        }
        if about.len() > LARGEST {
            return Err(wrong(&format!("larger than {} MB", LARGEST / 1024 / 1024)));
        }
        let data = fs::read(&path).map_err(|e| wrong(&e))?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Ok((name, data))
    }

    /// Puts a file into the folder, as "name (2).txt" if there is another one of that name.
    pub(super) fn write(&self, name: &str, data: &[u8]) -> Result<PathBuf, String> {
        let name = Path::new(name);
        let mut parts = name.components();
        let one = matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None));
        if !one || name.to_string_lossy().contains([':', '/', '\\']) {
            return Err(format!("{}: no name of a file", name.display()));
        }
        let stem = name.file_stem().unwrap_or_default().to_string_lossy();
        let end = name.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        for n in 1..1000 {
            let path = match n {
                1 => self.0.join(name),
                n => self.0.join(format!("{stem} ({n}){end}")),
            };
            // (got before)
            if fs::read(&path).is_ok_and(|there| there == data) {
                return Ok(shown(path));
            }
            match fs::File::create_new(&path) {
                Ok(mut f) => {
                    let written = f.write_all(data);
                    drop(f);
                    if let Err(e) = written {
                        let _ = fs::remove_file(&path);
                        return Err(format!("{}: {e}", path.display()));
                    }
                    return Ok(shown(path));
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
        }
        Err(format!("{}: there already", name.display()))
    }
}

/// A canonical path without Windows' `\\?\` in front.
fn shown(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_in_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let files = dir.path().join("files");
        fs::create_dir_all(files.join("sub")).unwrap();
        fs::write(dir.path().join("secret.txt"), "x").unwrap();
        fs::write(files.join("sub/a.txt"), "abc").unwrap();
        let f = Folder::open(&files).unwrap();
        assert_eq!(f.read("sub/a.txt"), Ok(("a.txt".into(), b"abc".to_vec())));
        assert!(f.read("../secret.txt").unwrap_err().contains("not in the folder"));
        let absolute = dir.path().join("secret.txt");
        assert!(f.read(&absolute.to_string_lossy()).unwrap_err().contains("not in the folder"));
        assert!(f.read("sub").unwrap_err().contains("no file"));
        assert!(f.read("none.txt").is_err());
        assert!(Folder::open(&absolute).is_err());
    }

    #[test]
    fn nothing_is_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let f = Folder::open(dir.path()).unwrap();
        let name = |data: &[u8]| {
            let path = f.write("a.txt", data).unwrap();
            path.file_name().unwrap().to_string_lossy().into_owned()
        };
        assert_eq!(name(b"1"), "a.txt");
        assert_eq!(name(b"2"), "a (2).txt");
        assert_eq!(name(b"1"), "a.txt");
        for wrong in ["../b.txt", "sub/b.txt", r"sub\b.txt", "..", "", "a.txt:stream", "/b"] {
            assert!(f.write(wrong, b"").is_err(), "{wrong}");
        }
    }
}
