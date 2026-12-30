//! Where the files of Paxon NT are: those next to a settings file, the folders of the data
//! folder, and the data, the accounts and the update helper of the system service.

use std::io;
use std::path::{Path, PathBuf};

/// The account of the system service on Linux.
pub const LINUX_ACCOUNT: &str = "paxon";
/// The account of the system service on macOS.
pub const MAC_ACCOUNT: &str = "_paxon";
/// The program as the Linux packages install it.
pub const LINUX_PROGRAM: &str = "/usr/bin/paxon-core";
/// The data of the Linux system service (`StateDirectory=paxon`).
pub const LINUX_DATA: &str = "/var/lib/paxon";
/// The data of the macOS system service.
pub const MAC_DATA: &str = "/Library/Application Support/Paxon NT";
/// The folder of the Windows system service below `%ProgramData%`.
pub const WINDOWS_DATA: &str = "Paxon NT";
/// The settings file in the data folder of a system service.
pub const SETTINGS_FILE: &str = "paxon.toml";
/// The request file of the Linux packages' helper.
pub const LINUX_REQUEST: &str = "/var/lib/paxon/update-request";
/// The name of the request file in the data folder of the Windows service.
pub const REQUEST_FILE: &str = "update-request";
/// The Windows service of the helper.
pub const WINDOWS_HELPER: &str = "PaxonCoreUpdate";

/// The settings file of the system service on this system.
pub fn system_config() -> PathBuf {
    system_data().join(SETTINGS_FILE)
}

/// The data folder of the system service on this system.
pub fn system_data() -> PathBuf {
    if cfg!(windows) {
        let base = std::env::var_os("ProgramData")
            .map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
        base.join(WINDOWS_DATA)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(MAC_DATA)
    } else {
        PathBuf::from(LINUX_DATA)
    }
}

/// `<stem>-<suffix>` next to `settings`.
pub fn sibling(settings: &Path, suffix: &str) -> PathBuf {
    let stem = settings.file_stem().and_then(|s| s.to_str()).unwrap_or("paxon");
    settings.with_file_name(format!("{stem}-{suffix}"))
}

/// The file of the clients for the settings file `settings`.
pub fn clients_path(settings: &Path) -> PathBuf {
    sibling(settings, "clients.toml")
}

/// The file with the state of the node (PaxNet) between two runs of the core, for the settings
/// file `settings`.
pub fn node_state_path(settings: &Path) -> PathBuf {
    sibling(settings, "paxnet.state")
}

/// The file with what visitors have set in the convers of the node, for the settings file
/// `settings`.
pub fn convers_path(settings: &Path) -> PathBuf {
    sibling(settings, "convers.toml")
}

/// The folder with the messages of the node's mailbox, for the settings file `settings`.
pub fn mailbox_path(settings: &Path) -> PathBuf {
    sibling(settings, "mailbox")
}

/// The file with the stations that take no SABME, for the settings file `settings`.
pub fn old_stations_path(settings: &Path) -> PathBuf {
    sibling(settings, "ax25.toml")
}

/// The file with the stations of the user access over AXUDP on the UDP port `port`, for the
/// settings file `settings`.
pub fn axudp_users_path(settings: &Path, port: u16) -> PathBuf {
    sibling(settings, &format!("axudp-{port}.state"))
}

/// The folder of the extensions for the settings file `settings`: programs of others that the
/// core starts. Nothing but the user puts something there, no backup and no window either.
pub fn extensions_path(settings: &Path) -> PathBuf {
    settings.with_file_name("extensions")
}

/// The folder of the journals and the input lines in the program's data folder.
pub fn text_buffers(data: &Path) -> PathBuf {
    data.join("Text Buffers")
}

/// The folder of received files in the data folder, for an account without folders of its own
/// (a service).
pub const RECEIVED: &str = "received";

/// Whether `path` is a file of keys (the lock file with the local key, the clients' keys, the
/// relay's key, the cores a window here connects to, the phones notified with their tokens, and
/// copies of them, also those [`crate::private::write_private`] left unfinished) or a backup that
/// holds them as they are (one waiting to be put back, one of what was there before): never given
/// to a client (CC-9).
pub fn secret(path: &Path) -> bool {
    let real = portable::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = real.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let files =
        ["core.lock", "clients.toml", "relay.key", "cores.toml", "remote.toml", "-push.toml"];
    let unfinished = ["-clients.tmp", "-relay.tmp", "-cores.tmp", "-remote.tmp", "-push.tmp"];
    let backups = ["-restore.zip", "before restore "];
    files.iter().chain(&unfinished).chain(&backups).any(|s| name.contains(s))
}

/// The error for a file of keys asked for.
pub fn keys_refused() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "a file of keys")
}
