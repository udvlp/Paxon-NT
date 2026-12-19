//! Paxon settings (general, display, monitor, devices, texts, sounds, remote commands, own
//! callsigns) and run state (windows, history, saved connections), stored as two TOML files
//! (`paxon.toml` and `state.toml`, see [`store`]); import of the settings of the earlier
//! Paxon (Delphi) from the registry on Windows or a .reg export anywhere.

mod color;
mod comma_text;
mod import;
mod load;
mod merge;
pub mod migrate;
pub mod reg;
pub mod reg_file;
#[cfg(windows)]
mod registry;
mod settings;
pub mod store;

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use color::{Color, ParseColorError};
pub use import::from_registry_tree;
pub use load::{Loaded, Warning};
pub use merge::merge_changes;
pub use migrate::CURRENT_VERSION;
pub use reg_file::RegFile;
pub use settings::*;
pub use store::{
    CLIENT_FILE_NAME, CLIENT_STATE_FILE_NAME, STATE_FILE_NAME, client_path, client_state_path,
    side_files, state_file_name, state_path,
};

/// Name of the settings file in the config folder.
pub const FILE_NAME: &str = "paxon.toml";

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Parse(toml::de::Error),
    /// A settings file of a newer format than this program knows ([`CURRENT_VERSION`])
    Newer(u32),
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
            Error::Newer(v) => write!(f, "settings file: written by a newer Paxon (format {v})"),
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
            Error::Newer(_) | Error::NoPaxonKey | Error::Unsupported => None,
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

    /// Reads a settings file with the files next to it: the state file ([`state_path`]) and
    /// those of the window ([`client_path`], [`client_state_path`]); missing values get their
    /// defaults, a missing file gives the defaults altogether. Any value that cannot be read
    /// fails the whole file: the program itself reads with [`Config::load_tolerant`].
    pub fn load(path: &Path) -> Result<Config, Error> {
        Self::load_strict(path, 3)
    }

    /// [`Config::load`] of the core's files alone, the settings and the state file: the
    /// window's files next to them (written perhaps by a newer window) neither fail nor change
    /// what the core reads (CC-19).
    pub fn load_core(path: &Path) -> Result<Config, Error> {
        Self::load_strict(path, 1)
    }

    /// The settings file `path` with the first `sides` of its side files.
    fn load_strict(path: &Path, sides: usize) -> Result<Config, Error> {
        let mut texts = Vec::new();
        for (name, side) in store::side_files(path).into_iter().take(sides) {
            texts.push((name, read_if_there(&side)?));
        }
        let text = read_if_there(path)?;
        load::strict(text.as_deref().unwrap_or(""), &side_texts(&texts))
    }

    /// The settings of a file, all or nothing: a value that cannot be read is an error, and
    /// so is a file of a newer format ([`Error::Newer`]). A file of an earlier format is
    /// brought to the current one first ([`migrate`]).
    pub fn from_toml(text: &str) -> Result<Config, Error> {
        load::strict(text, &load::Sides::default())
    }

    /// Reads a settings file as [`Config::from_toml_tolerant`], with the run state of the
    /// state file next to it ([`state_path`]) if there is one, else the run state the settings
    /// file has (written before there was a state file). A missing file gives the defaults. A
    /// state file that cannot be read at all (no access, locked, no UTF-8, no TOML) is listed
    /// in the warnings, as a section named like the file ([`store::state_file_name`]), and
    /// the run state is that of the settings file then; only the settings file itself can
    /// make this an error. Its format counts as that of the settings: a newer one is
    /// [`Loaded::newer`].
    pub fn load_tolerant(path: &Path) -> Result<Loaded<Config>, Error> {
        Self::load_tolerant_of(path, 3)
    }

    /// [`Config::load_tolerant`] of the core's files alone, the settings and the state file
    /// ([`Config::load_core`]).
    pub fn load_core_tolerant(path: &Path) -> Result<Loaded<Config>, Error> {
        Self::load_tolerant_of(path, 1)
    }

    /// The settings file `path` with the first `sides` of its side files.
    fn load_tolerant_of(path: &Path, sides: usize) -> Result<Loaded<Config>, Error> {
        let mut texts = Vec::new();
        let mut unread = Vec::new();
        for (name, side) in store::side_files(path).into_iter().take(sides) {
            match read_if_there(&side) {
                Ok(text) => texts.push((name, text)),
                Err(e) => unread.push(Warning { section: name, error: e.to_string() }),
            }
        }
        let sides = side_texts(&texts);
        let mut loaded = match read_if_there(path)? {
            Some(text) => load::tolerant(&text, &sides)?,
            None if texts.iter().any(|(_, t)| t.is_some()) => load::tolerant("", &sides)?,
            None => Loaded { value: Config::default(), warnings: Vec::new(), newer: None },
        };
        loaded.warnings.splice(0..0, unread);
        Ok(loaded)
    }

    /// The core's part of these settings (a text of the settings file, as
    /// [`Config::settings_toml`] gives it) in place of theirs; the window's part, the run
    /// state and the saved connections stay (those of a device that is gone go with it).
    pub fn with_core_settings(&self, text: &str) -> Result<Loaded<Config>, Error> {
        let state = self.state_toml()?;
        let client = self.client_toml()?;
        let client_state = self.client_state_toml()?;
        let side = |text| Some(load::StateText { name: "".into(), text });
        let sides = load::Sides {
            state: side(&state),
            client: side(&client),
            client_state: side(&client_state),
        };
        load::tolerant(text, &sides)
    }

    /// The settings of a file, as far as they can be read: only a file that is no TOML at
    /// all, or has a `version` that is no number from 0 on, is an error. Every top-level
    /// section is read on its own. A value that cannot be read (a number out of range, a
    /// name this version does not know) keeps its default and is listed in the warnings,
    /// also a value of a device, of a saved connection or of another entry of a list; an
    /// entry that cannot be read at all (a device of an unknown `type`) is left out and
    /// listed.
    ///
    /// Whoever saves after warnings writes a file without what was not read: keep the
    /// original first. A file of a newer format is read as far as this program knows it
    /// ([`Loaded::newer`]) and must not be written over.
    ///
    /// For every format, lines of the texts and of the layer 2 parameters that end in
    /// CR LF (a file saved by an editor that way) end in LF.
    pub fn from_toml_tolerant(text: &str) -> Result<Loaded<Config>, Error> {
        load::tolerant(text, &load::Sides::default())
    }

    /// Settings and run state in one text, as settings files were before the state file;
    /// [`Config::from_toml`] reads it. The files are written by [`Config::save`].
    pub fn to_toml(&self) -> Result<String, Error> {
        store::whole_toml(self)
    }

    /// Writes all files of the settings: those of the window ([`Config::save_client`]), then
    /// those of the core ([`Config::save_core`]). A program with the core in its own process
    /// writes this way.
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        self.save_client(path)?;
        self.save_core(path)
    }

    /// Writes the core's files: the settings file `path` ([`Config::settings_toml`]) and the
    /// state file next to it ([`state_path`], [`Config::state_toml`]), each atomically: into a
    /// temporary file next to it, then renamed over the old one, so a crash leaves either the
    /// old or the new file. A file that has the text already is not written. The state file
    /// goes first: should the settings file then fail, the state is not read from it any more
    /// but from the state file.
    ///
    /// A settings file that still has the window's settings (written before they had files of
    /// their own) is kept as `<name>.bak` first, its state file as well, and the window's files
    /// are written if there are none yet: they take over what the old files had.
    pub fn save_core(&self, path: &Path) -> Result<(), Error> {
        if store::unsplit(path) {
            store::keep_copy(path)?;
            store::keep_copy(&state_path(path))?;
        }
        if !client_path(path).exists() {
            // (only where there are none: those the window writes meanwhile stay, CC-33)
            store::write_new(&client_state_path(path), &self.client_state_toml()?)?;
            store::write_new(&client_path(path), &self.client_toml()?)?;
        }
        let settings = self.settings_toml()?;
        let state = self.state_toml()?;
        store::write_if_changed(&state_path(path), &state)?;
        store::write_if_changed(path, &settings)?;
        Ok(())
    }

    /// Writes the window's files next to the settings file `path`: its settings
    /// ([`client_path`], [`Config::client_toml`]) and its run state ([`client_state_path`],
    /// [`Config::client_state_toml`]), the state first. A window on a core in its own process
    /// writes only these: the core's files are the core's.
    pub fn save_client(&self, path: &Path) -> Result<(), Error> {
        let settings = self.client_toml()?;
        let state = self.client_state_toml()?;
        store::write_if_changed(&client_state_path(path), &state)?;
        store::write_if_changed(&client_path(path), &settings)?;
        Ok(())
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

/// The files read with a settings file ([`store::sides`]) as the reader takes them.
fn side_texts(texts: &[(String, Option<String>)]) -> load::Sides<'_> {
    let side = |i: usize| {
        let (name, text) = texts.get(i)?;
        Some(load::StateText { name: name.as_str().into(), text: text.as_deref()? })
    };
    load::Sides { state: side(0), client: side(1), client_state: side(2) }
}

/// The text of the file `path`; none if there is none.
fn read_if_there(path: &Path) -> Result<Option<String>, Error> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Makes the new name of a renamed file durable: on Unix the rename lives in the folder, which
/// is written on its own. Best effort, the file itself is in place already.
fn sync_dir(file: &Path) {
    #[cfg(unix)]
    if let Some(dir) = file.parent() {
        let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
        if let Ok(d) = fs::File::open(dir) {
            let _ = d.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = file;
}

#[cfg(test)]
mod tests;

/// The revision of a text of the core's settings ([`Config::settings_toml`]): the same for
/// the same text on every system and in every version (FNV-1a, its lower 53 bits: a number
/// JavaScript keeps exactly). A window that
/// changes the core's settings names the revision it started from; the core refuses the
/// change if its settings have changed since.
pub fn revision(text: &str) -> u64 {
    let h = text
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    h & ((1 << 53) - 1)
}

#[cfg(test)]
mod revision_tests {
    #[test]
    fn a_revision_is_the_same_everywhere() {
        assert_eq!(super::revision(""), 0x0012_9ce4_8422_2325);
        assert_eq!(super::revision("a"), 0x0003_dc4c_8601_ec8c);
        assert_ne!(super::revision("channels = 4"), super::revision("channels = 5"));
    }
}
