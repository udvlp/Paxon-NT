//! Files of the station database: they hold passwords in plain text, so on Unix only the owner
//! may read them, and they are replaced atomically.

use portable::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

/// Creates (or empties) a file only the owner may read and write (Unix: mode 0600, also for a
/// file that exists with wider rights; elsewhere the rights of the folder apply). Opened for
/// reading too (a compound file reads what it wrote).
fn create_private(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true).write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

/// Takes the rights of group and others from a file or folder (Unix; elsewhere nothing).
/// `mode` is 0600 for a file, 0700 for a folder. Best effort: a file of another owner stays.
pub(crate) fn restrict(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(m) = fs::metadata(path)
            && m.permissions().mode() & 0o077 != 0
        {
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
        }
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
}

/// `Stations.json.tmp`, the new contents while saving.
pub(crate) fn tmp_name(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    PathBuf::from(tmp)
}

/// Replaces `path` by what `write` puts into a private temporary file next to it: the file is
/// renamed over the old one only after the new contents are on disk, so a crash leaves the old
/// or the new file. After an error the temporary file is gone and `path` is unchanged.
pub(crate) fn write_atomic(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let tmp = tmp_name(path);
    let result = (|| {
        let mut f = create_private(&tmp)?;
        write(&mut f)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    match result {
        Ok(()) => {
            sync_dir(path);
            Ok(())
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Makes the new name of a renamed file durable: on Unix the rename lives in the folder, which
/// is written on its own. Best effort, the file itself is in place already.
fn sync_dir(file: &Path) {
    #[cfg(unix)]
    if let Some(dir) = file.parent() {
        let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = file;
}
