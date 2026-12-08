//! Paxon settings (general, display, monitor, devices, texts, sounds, remote commands, own
//! callsigns, windows, history), stored as a TOML file; import of the settings of the earlier
//! Paxon (Delphi) from the registry on Windows or a .reg export anywhere.

mod color;
mod comma_text;
mod compat;
mod import;
pub mod reg;
pub mod reg_file;
#[cfg(windows)]
mod registry;
mod settings;

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub use color::{Color, ParseColorError};
pub use import::from_registry_tree;
pub use reg_file::RegFile;
pub use settings::*;

/// Name of the settings file in the config folder.
pub const FILE_NAME: &str = "paxon.toml";

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Parse(toml::de::Error),
    Serialize(toml::ser::Error),
    /// A .reg file that cannot be read
    RegFile(reg_file::ParseError),
    /// A .reg file without the Paxon branch
    NoPaxonKey,
    /// Reading the registry is only possible on Windows
    Unsupported,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Parse(e) => write!(f, "settings file: {e}"),
            Error::Serialize(e) => write!(f, "settings: {e}"),
            Error::RegFile(e) => write!(f, ".reg file: {e}"),
            Error::NoPaxonKey => write!(f, ".reg file: no key …\\{}", reg_file::PAXON_KEY),
            Error::Unsupported => write!(f, "the registry exists on Windows only"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            Error::Parse(e) => Some(e),
            Error::Serialize(e) => Some(e),
            Error::RegFile(e) => Some(e),
            Error::NoPaxonKey | Error::Unsupported => None,
        }
    }
}

impl From<reg_file::ParseError> for Error {
    fn from(e: reg_file::ParseError) -> Self {
        Error::RegFile(e)
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl Config {
    /// The settings file in the platform's config folder: %APPDATA%\Paxon on Windows,
    /// ~/.config/paxon on Linux, ~/Library/Application Support/Paxon on macOS.
    pub fn default_path() -> Option<PathBuf> {
        let folder = if cfg!(any(windows, target_os = "macos")) { "Paxon" } else { "paxon" };
        dirs::config_dir().map(|d| d.join(folder).join(FILE_NAME))
    }

    /// Reads a settings file; missing values get their defaults, a missing file gives the
    /// defaults altogether.
    pub fn load(path: &Path) -> Result<Config, Error> {
        match fs::read_to_string(path) {
            Ok(text) => Config::from_toml(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn from_toml(text: &str) -> Result<Config, Error> {
        let mut c: Config = toml::from_str(text).map_err(Error::Parse)?;
        c.normalize();
        Ok(c)
    }

    pub fn to_toml(&self) -> Result<String, Error> {
        let body = toml::to_string_pretty(self).map_err(Error::Serialize)?;
        Ok(format!("# Paxon settings\n\n{body}"))
    }

    /// Writes the settings file atomically: into a temporary file next to it, then renamed
    /// over the old one, so a crash leaves either the old or the new file.
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        let text = self.to_toml()?;
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir)?;
        }
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        let result = (|| {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            drop(f);
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result.map_err(Error::from)
    }

    /// The program's App Paths entry under HKEY_CURRENT_USER, written
    /// when it names another file (Windows only; elsewhere nothing to do). True when written.
    pub fn register_app_path(exe: &std::path::Path) -> Result<bool, Error> {
        #[cfg(windows)]
        {
            Ok(registry::register_app_path(exe)?)
        }
        #[cfg(not(windows))]
        {
            let _ = exe;
            Ok(false)
        }
    }

    /// Imports the old settings from HKCU\Software\Ulf Haueisen\Paxon.
    pub fn import_registry() -> Result<Config, Error> {
        #[cfg(windows)]
        {
            let tree = registry::read_paxon_branch()?;
            Ok(from_registry_tree(&tree))
        }
        #[cfg(not(windows))]
        {
            Err(Error::Unsupported)
        }
    }

    /// Imports the old settings from a .reg export of their registry branch
    /// (regedit: export HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon).
    pub fn import_reg_file(path: &Path) -> Result<Config, Error> {
        let bytes = fs::read(path)?;
        Config::import_reg_bytes(&bytes)
    }

    pub fn import_reg_bytes(bytes: &[u8]) -> Result<Config, Error> {
        let file = RegFile::parse(bytes)?;
        let tree = file.paxon_branch().ok_or(Error::NoPaxonKey)?;
        Ok(from_registry_tree(&tree))
    }
}

#[cfg(test)]
mod tests;
