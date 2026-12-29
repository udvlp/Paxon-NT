//! `extension.toml`: what an extension is and what can be set, read without starting it.
//!
//! ```toml
//! id = "example"               # the name of its folder and of its program
//! name = "Example modem"
//! version = "1.0.0"
//! interface = 1                # paxon_addon::VERSION it was built for
//! kind = "modem"
//! pings = true                 # it asks stations whether they hear this one
//! views = true                 # it tells how it stands, for View › Modem
//! digipeaters = 2              # so many stand in a path at most
//!
//! [text]                       # a sentence about it; German and English are a must
//! de = "Ein Beispiel."
//! en = "An example."
//!
//! [[setting]]
//! key = "speed"
//! type = "choice"
//! default = "slow"
//! label = { de = "Geschwindigkeit", en = "Speed" }
//!
//! [[setting.choice]]
//! value = "slow"
//! label = { de = "langsam", en = "slow" }
//!
//! [[setting.choice]]
//! value = "fast"
//! label = { de = "schnell", en = "fast" }
//! hint = { de = "Braucht ein starkes Signal.", en = "Needs a strong signal." }
//! ```
//!
//! A choice can change what the modem is with it: its `name`, `radio` (what the stored names of
//! its radio channel begin with), `pings` and `digipeaters`.
//!
//! The program lies in the folder of its system: `windows-x86_64/example.exe`,
//! `linux-aarch64/example`, `macos/example` ([`platforms`]).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{OLDEST, VERSION};

/// The file in the folder of an extension.
pub const FILE: &str = "extension.toml";
/// The folder of the extensions, beside the settings.
pub const FOLDER: &str = "extensions";
/// A longer file is none of ours.
const MAX_FILE: u64 = 256 << 10;
/// Settings at most: the dialog has room for so many.
pub const MAX_SETTINGS: usize = 6;
/// Digipeaters in a path at most.
const MAX_DIGIPEATERS: u8 = 8;

/// A text in the languages of the program.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Text(pub BTreeMap<String, String>);

impl Text {
    /// In the language `code` ("fr"), else in English.
    pub fn in_language(&self, code: &str) -> &str {
        let of = |code: &str| self.0.get(code).map(String::as_str);
        of(&code.to_ascii_lowercase()).or_else(|| of("en")).unwrap_or_default()
    }

    fn is_whole(&self) -> bool {
        ["de", "en"].iter().all(|l| self.0.get(*l).is_some_and(|t| !t.trim().is_empty()))
    }
}

/// What an extension is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A modem at the sound card with links of its own.
    Modem,
    /// One of a later version.
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Description {
    pub id: String,
    pub name: String,
    pub version: String,
    pub interface: u32,
    pub kind: Kind,
    #[serde(default)]
    pub pings: bool,
    #[serde(default)]
    pub views: bool,
    #[serde(default)]
    pub digipeaters: u8,
    /// What the stored names of its radio channel begin with; the ID in capital letters without
    /// it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio: Option<String>,
    pub text: Text,
    #[serde(default, rename = "setting", skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<Setting>,
}

/// Something that can be set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setting {
    pub key: String,
    pub label: Text,
    pub default: String,
    #[serde(flatten)]
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Value {
    Choice {
        #[serde(rename = "choice")]
        choices: Vec<Choice>,
    },
    Number {
        min: i64,
        max: i64,
    },
    /// "yes" or "no".
    Switch,
    Text {
        /// Characters at most.
        max: usize,
    },
    /// One of a later version.
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: Text,
    /// Stands below the settings while it is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pings: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digipeaters: Option<u8>,
}

/// What the modem is with the settings chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub name: String,
    pub radio: String,
    pub pings: bool,
    pub digipeaters: u8,
}

/// Why an extension cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// There is no such folder, or no description in it.
    Missing(PathBuf),
    /// The description cannot be read or says something wrong.
    Description(String),
    /// It was built for another version of the interface.
    Interface(u32),
    /// It has no program for this system.
    Program(PathBuf),
    /// Others may change the file or folder.
    Open(PathBuf),
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::Missing(path) => write!(f, "{} does not exist", path.display()),
            Fault::Description(e) => write!(f, "{FILE}: {e}"),
            Fault::Interface(v) => {
                write!(f, "it has version {v} of the interface, this program {OLDEST} to {VERSION}")
            }
            Fault::Program(path) => write!(f, "no program for this system ({})", path.display()),
            Fault::Open(path) => write!(f, "other users can change {}", path.display()),
        }
    }
}

impl std::error::Error for Fault {}

/// An ID: small letters, digits and hyphens, a letter first.
pub fn is_id(id: &str) -> bool {
    id.len() <= 32
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A name that goes into lists and stored names.
fn is_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 40 && !name.chars().any(char::is_control)
}

fn is_radio(radio: &str) -> bool {
    !radio.is_empty() && radio.len() <= 16 && radio.chars().all(|c| c.is_ascii_alphanumeric())
}

impl Setting {
    /// Whether it can have this value.
    pub fn takes(&self, value: &str) -> bool {
        match &self.value {
            Value::Choice { choices } => choices.iter().any(|c| c.value == value),
            Value::Number { min, max } => {
                value.parse::<i64>().is_ok_and(|n| (*min..=*max).contains(&n))
            }
            Value::Switch => matches!(value, "yes" | "no"),
            Value::Text { max } => {
                value.chars().count() <= *max && !value.chars().any(char::is_control)
            }
            Value::Other => false,
        }
    }

    /// The choice with this value.
    fn choice(&self, value: &str) -> Option<&Choice> {
        let Value::Choice { choices } = &self.value else { return None };
        choices.iter().find(|c| c.value == value)
    }
}

impl Description {
    /// Reads the text of the file. What it says is checked, not whether the program is there.
    pub fn parse(text: &str) -> Result<Description, Fault> {
        /// What says whether the rest can be read.
        #[derive(Deserialize)]
        struct First {
            interface: u32,
        }
        let wrong = |e: toml::de::Error| Fault::Description(e.message().to_string());
        let First { interface } = toml::from_str(text).map_err(wrong)?;
        if !(OLDEST..=VERSION).contains(&interface) {
            return Err(Fault::Interface(interface));
        }
        let d: Description = toml::from_str(text).map_err(wrong)?;
        d.check().map_err(Fault::Description)?;
        Ok(d)
    }

    fn check(&self) -> Result<(), String> {
        let must = |ok: bool, what: &str| if ok { Ok(()) } else { Err(what.to_string()) };
        must(is_id(&self.id), "id: small letters, digits and hyphens only")?;
        must(self.kind == Kind::Modem, "kind: there is only \"modem\"")?;
        must(is_name(&self.name), "name")?;
        must(self.settings.len() <= MAX_SETTINGS, "setting: 6 at most")?;
        must(is_name(&self.version), "version")?;
        must(self.text.is_whole(), "text: German and English are needed")?;
        must(self.radio.as_deref().is_none_or(is_radio), "radio: letters and digits only")?;
        must(self.digipeaters <= MAX_DIGIPEATERS, "digipeaters: 8 at most")?;
        for (i, s) in self.settings.iter().enumerate() {
            let must = |ok, what: &str| must(ok, &format!("setting {}: {what}", s.key));
            must(is_id(&s.key), "key: small letters, digits and hyphens only")?;
            must(self.settings[..i].iter().all(|o| o.key != s.key), "is there twice")?;
            must(s.label.is_whole(), "label: German and English are needed")?;
            must(s.takes(&s.default), "default: no value of it")?;
            let Value::Choice { choices } = &s.value else { continue };
            for (n, c) in choices.iter().enumerate() {
                must(choices[..n].iter().all(|o| o.value != c.value), "a choice is there twice")?;
                must(c.label.is_whole(), "choice: German and English are needed")?;
                must(c.hint.as_ref().is_none_or(Text::is_whole), "hint: German and English")?;
                must(c.name.as_deref().is_none_or(is_name), "choice: name")?;
                must(c.radio.as_deref().is_none_or(is_radio), "choice: radio")?;
                must(c.digipeaters.is_none_or(|d| d <= MAX_DIGIPEATERS), "choice: digipeaters")?;
            }
        }
        Ok(())
    }

    /// The values the extension gets: those of `stored` that are possible, else the default.
    pub fn values(&self, stored: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let value = |s: &Setting| match stored.get(&s.key) {
            Some(v) if s.takes(v) => v.clone(),
            _ => s.default.clone(),
        };
        self.settings.iter().map(|s| (s.key.clone(), value(s))).collect()
    }

    /// The choices made with these values.
    fn choices<'a>(
        &'a self,
        values: &'a BTreeMap<String, String>,
    ) -> impl DoubleEndedIterator<Item = &'a Choice> {
        self.settings.iter().filter_map(|s| s.choice(values.get(&s.key).unwrap_or(&s.default)))
    }

    /// What the modem is with these values.
    pub fn chosen(&self, values: &BTreeMap<String, String>) -> Chosen {
        let mut chosen = Chosen {
            name: self.name.clone(),
            radio: self.radio.clone().unwrap_or_else(|| self.id.replace('-', "").to_uppercase()),
            pings: self.pings,
            digipeaters: self.digipeaters,
        };
        for c in self.choices(values) {
            chosen.name = c.name.clone().unwrap_or(chosen.name);
            chosen.radio = c.radio.clone().unwrap_or(chosen.radio);
            chosen.pings = c.pings.unwrap_or(chosen.pings);
            chosen.digipeaters = c.digipeaters.unwrap_or(chosen.digipeaters);
        }
        chosen
    }

    /// The hints of the choices made.
    pub fn hints<'a>(&'a self, values: &'a BTreeMap<String, String>) -> Vec<&'a Text> {
        self.choices(values).filter_map(|c| c.hint.as_ref()).collect()
    }
}

/// An extension in its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub description: Description,
    pub program: PathBuf,
}

/// The folders of the programs that run here, the best one first.
pub fn platforms() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["macos"]
    } else if cfg!(all(windows, target_arch = "x86_64")) {
        &["windows-x86_64", "windows-x86"]
    } else if cfg!(all(windows, target_arch = "aarch64")) {
        &["windows-aarch64", "windows-x86_64", "windows-x86"]
    } else if cfg!(windows) {
        &["windows-x86"]
    } else if cfg!(target_arch = "x86_64") {
        &["linux-x86_64"]
    } else if cfg!(target_arch = "aarch64") {
        &["linux-aarch64"]
    } else if cfg!(target_arch = "arm") {
        &["linux-armv7"]
    } else {
        &["linux-i686"]
    }
}

/// Looks for the extension `id` in the folder of the extensions.
pub fn find(folder: &Path, id: &str) -> Result<Found, Fault> {
    let own = folder.join(id);
    let file = own.join(FILE);
    let missing = |_| Fault::Missing(file.clone());
    // (also so that no ID leads out of the folder)
    if !is_id(id) || fs::symlink_metadata(&own).map_err(missing)?.is_symlink() {
        return Err(Fault::Missing(file));
    }
    let meta = fs::metadata(&file).map_err(missing)?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err(Fault::Description("no such file".into()));
    }
    let text = fs::read_to_string(&file).map_err(|e| Fault::Description(e.to_string()))?;
    let description = Description::parse(&text)?;
    if description.id != id {
        let what = format!("id: \"{}\" is not the name of the folder", description.id);
        return Err(Fault::Description(what));
    }
    let name = format!("{id}{}", std::env::consts::EXE_SUFFIX);
    let program = (platforms().iter().map(|p| own.join(p).join(&name)))
        .find(|p| p.is_file())
        .ok_or_else(|| Fault::Program(Path::new(platforms()[0]).join(&name)))?;
    // a link in the folder may lead elsewhere
    let whole = |p: &Path| fs::canonicalize(p).map_err(|_| Fault::Program(p.to_path_buf()));
    if !whole(&program)?.starts_with(whole(&own)?) {
        return Err(Fault::Program(program));
    }
    for part in program.ancestors().take_while(|p| *p != folder).chain([folder, &file]) {
        if can_others_change(part) {
            return Err(Fault::Open(part.to_path_buf()));
        }
    }
    Ok(Found { description, program })
}

/// All of the folder, by their IDs, those that cannot be used too.
pub fn all(folder: &Path) -> Vec<(String, Result<Found, Fault>)> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let mut ids: Vec<String> = (entries.flatten())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|id| is_id(id))
        .collect();
    ids.sort();
    ids.into_iter().map(|id| (id.clone(), find(folder, &id))).collect()
}

/// Whether other users than the one this program runs as, and root, may write there.
#[cfg(unix)]
fn can_others_change(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: it takes nothing and cannot fail
    let user = unsafe { libc::geteuid() };
    fs::metadata(path).is_ok_and(|m| {
        // (a group of the user's own name is the default of many systems: only what everybody
        // may write counts, and what belongs to somebody else)
        m.mode() & 0o002 != 0 || (m.uid() != 0 && m.uid() != user)
    })
}

/// On Windows the folder has the rights of the folder of the settings.
#[cfg(not(unix))]
fn can_others_change(_path: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
        id = "example"
        name = "Example modem"
        version = "1.0.0"
        interface = 1
        kind = "modem"
        pings = true
        digipeaters = 2
        later = "a key of a later version"
        text = { de = "Ein Beispiel.", en = "An example." }

        [[setting]]
        key = "speed"
        type = "choice"
        default = "slow"
        label = { de = "Geschwindigkeit", en = "Speed" }

        [[setting.choice]]
        value = "slow"
        label = { de = "langsam", en = "slow" }

        [[setting.choice]]
        value = "fast"
        label = { de = "schnell", en = "fast" }
        hint = { de = "Braucht viel.", en = "Needs much." }
        name = "Fast modem"
        radio = "FAST"
        pings = false

        [[setting]]
        key = "tries"
        type = "number"
        default = "10"
        min = 1
        max = 20
        label = { de = "Versuche", en = "Tries" }
    "#;

    fn values(speed: &str, tries: &str) -> BTreeMap<String, String> {
        [("speed", speed), ("tries", tries)].map(|(k, v)| (k.to_string(), v.to_string())).into()
    }

    #[test]
    fn what_a_choice_changes() {
        let d = Description::parse(EXAMPLE).unwrap();
        assert_eq!(d.values(&BTreeMap::new()), values("slow", "10"));
        assert_eq!(d.values(&values("fast", "21")), values("fast", "10"));
        let slow = d.chosen(&values("slow", "10"));
        let name = "Example modem".to_string();
        assert_eq!(slow, Chosen { name, radio: "EXAMPLE".into(), pings: true, digipeaters: 2 });
        let chosen = values("fast", "10");
        let fast = d.chosen(&chosen);
        let name = "Fast modem".to_string();
        assert_eq!(fast, Chosen { name, radio: "FAST".into(), pings: false, digipeaters: 2 });
        let hints: Vec<&str> = d.hints(&chosen).iter().map(|h| h.in_language("fr")).collect();
        assert_eq!(hints, ["Needs much."]);
        assert_eq!(d.text.in_language("de"), "Ein Beispiel.");
    }

    #[test]
    fn what_is_wrong_is_named() {
        let with = |from: &str, to: &str| {
            assert!(EXAMPLE.contains(from), "{from}");
            Description::parse(&EXAMPLE.replacen(from, to, 1)).unwrap_err()
        };
        assert_eq!(with("interface = 1", "interface = 99"), Fault::Interface(99));
        for (from, to, what) in [
            ("id = \"example\"", "id = \"../up\"", "id"),
            ("default = \"slow\"", "default = \"no\"", "setting speed: default"),
            ("de = \"Ein Beispiel.\", ", "", "text"),
            ("key = \"tries\"", "key = \"speed\"", "setting speed: is there twice"),
            ("radio = \"FAST\"", "radio = \"A:B\"", "setting speed: choice: radio"),
            ("max = 20", "max = 5", "setting tries: default"),
        ] {
            let Fault::Description(e) = with(from, to) else { panic!("{from}") };
            assert!(e.starts_with(what), "{e}");
        }
        assert!(matches!(with("kind = \"modem\"", "kind = \"oven\""), Fault::Description(_)));
    }

    #[test]
    fn extensions_are_found_in_their_folders() {
        let dir = tempfile::tempdir().unwrap();
        assert!(all(&dir.path().join("none")).is_empty());
        let put = |id: &str, text: &str, program: Option<&str>| {
            let own = dir.path().join(id);
            fs::create_dir_all(&own).unwrap();
            fs::write(own.join(FILE), text).unwrap();
            if let Some(platform) = program {
                fs::create_dir(own.join(platform)).unwrap();
                let name = format!("{id}{}", std::env::consts::EXE_SUFFIX);
                fs::write(own.join(platform).join(name), "").unwrap();
            }
        };
        let last = platforms().last().unwrap();
        put("example", EXAMPLE, Some(last));
        put("other", EXAMPLE, Some(last));
        put("bare", &EXAMPLE.replace("\"example\"", "\"bare\""), None);
        fs::create_dir(dir.path().join("empty")).unwrap();
        fs::write(dir.path().join("a-file"), "").unwrap();
        let found = all(dir.path());
        let ids: Vec<&str> = found.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["bare", "empty", "example", "other"]);
        assert!(matches!(found[0].1, Err(Fault::Program(_))));
        assert!(matches!(found[1].1, Err(Fault::Missing(_))));
        let example = found[2].1.as_ref().unwrap();
        assert!(example.program.starts_with(dir.path().join("example").join(last)));
        assert!(matches!(found[3].1, Err(Fault::Description(_))));
        for id in ["..", "example/..", "", "Example"] {
            assert!(matches!(find(dir.path(), id), Err(Fault::Missing(_))), "{id}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn what_others_can_change_is_not_started() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("example").join(platforms()[0]);
        fs::create_dir_all(&folder).unwrap();
        fs::write(dir.path().join("example").join(FILE), EXAMPLE).unwrap();
        fs::write(folder.join("example"), "").unwrap();
        assert!(find(dir.path(), "example").is_ok());
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o777)).unwrap();
        assert_eq!(find(dir.path(), "example"), Err(Fault::Open(folder)));
    }
}
