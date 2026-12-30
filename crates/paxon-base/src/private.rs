//! Files only their user may read and write: those with keys.

use portable::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Opens (creating) a file only its user may read and write; `truncate` empties it.
pub fn open_private(path: &Path, truncate: bool) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(true).write(true).create(true).truncate(truncate);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)
}

/// Makes a file only its user may read and write, which is to be renamed over another
/// ([`config::store::create_tmp`]).
pub fn create_private(tmp: &Path) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    config::store::create_tmp(tmp, &mut o)
}

/// Writes a file only its user may read and write (keys); the user of the file it replaces,
/// or of its folder ([`config::store::keep_owner`]).
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = create_private(&tmp)?;
        config::store::keep_owner(&f, path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    portable::fs::rename(&tmp, path)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A link in place of the file written first is not followed (`paxon-clients.tmp` in the
    /// folder of a service, written by root), and its rights are the user's alone.
    #[test]
    fn a_link_in_place_of_the_new_file_is_not_followed() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (path, other) = (dir.path().join("keys.toml"), dir.path().join("other"));
        portable::fs::write(&other, "other").unwrap();
        std::os::unix::fs::symlink(&other, dir.path().join("keys.tmp")).unwrap();
        write_private(&path, b"key").unwrap();
        assert_eq!(portable::fs::read(&other).unwrap(), b"other");
        assert_eq!(portable::fs::read(&path).unwrap(), b"key");
        let meta = portable::fs::symlink_metadata(&path).unwrap();
        assert!(meta.is_file() && meta.permissions().mode() & 0o777 == 0o600);
    }
}
