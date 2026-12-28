//! Reading a settings file: its syntax, its format ([`crate::migrate`]), then the settings
//! section by section, so that one value that cannot be read costs that value and not the
//! file. The file of the run state (`state.toml`, [`crate::store`]) and those of the window
//! (`client.toml`, `client.state.toml`) are read the same way and put into the settings before
//! they are read.

use std::borrow::Cow;

use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::{Table, Value};

use crate::migrate::{self, CURRENT_VERSION};
use crate::settings::{Config, Experiment};
use crate::{Error, store};

/// The text of a state file, with its name for the warnings.
pub(crate) struct StateText<'a> {
    pub name: Cow<'a, str>,
    pub text: &'a str,
}

/// The files read with a settings file, those there are.
#[derive(Default)]
pub(crate) struct Sides<'a> {
    /// The run state of the core (`state.toml`).
    pub state: Option<StateText<'a>>,
    /// The settings of the window (`client.toml`).
    pub client: Option<StateText<'a>>,
    /// The run state of the window (`client.state.toml`).
    pub client_state: Option<StateText<'a>>,
}

/// What was read, and what of it could not be.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded<T> {
    pub value: T,
    /// Parts of the file that were not taken; they have their defaults in `value`. Saving
    /// `value` loses what the file had there.
    pub warnings: Vec<Warning>,
    /// The format of the file, if it is a newer one than this program knows
    /// ([`CURRENT_VERSION`]): `value` is what this program knows of it. Such a file must not
    /// be written over, it would lose what the newer program keeps there.
    pub newer: Option<u32>,
}

/// A part of the settings file that could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// Where: a section (`sounds`), a value of it (`general.channels`), an entry of a list
    /// counted from 1 (`devices[2]`) or a value of that entry
    /// (`devices[1].saved_connections[2].station_type`).
    pub section: String,
    pub error: String,
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.section, self.error)
    }
}

/// The table of a settings file in the current format, and the format it had. A `version`
/// that is no number from 0 on names no format: the file is not read.
pub(crate) fn current_table(text: &str) -> Result<(Table, u32), Error> {
    let mut table: Table = toml::from_str(text).map_err(Error::Parse)?;
    let version = match table.remove("version") {
        None => 0,
        // (more than any format will have: a newer one)
        Some(Value::Integer(n)) if n >= 0 => u32::try_from(n).unwrap_or(u32::MAX),
        Some(other) => {
            let e = format!("version = {other}: no format of the settings file");
            return Err(Error::Parse(serde::de::Error::custom(e)));
        }
    };
    if version == 0 {
        migrate::v0_to_v1(&mut table);
    }
    migrate::line_ends(&mut table);
    migrate::saved_links(&mut table);
    Ok((table, version))
}

/// The table of the settings file `text` with the run state of the state file `state` put in
/// ([`store::put_state`]), and the newer format of the two. Without `state` the settings
/// file's own run state stays (a file written before there was a state file). A state file
/// that is no TOML, or names no format, is an error for the strict reader (`warnings` none);
/// the tolerant one lists it and keeps the settings file's run state.
fn tables(
    text: &str,
    sides: &Sides,
    mut warnings: Option<&mut Vec<Warning>>,
) -> Result<(Table, u32), Error> {
    let (mut table, mut version) = current_table(text)?;
    let files = [
        (&sides.state, None),
        (&sides.client, Some(&store::CLIENT_SETTINGS[..])),
        (&sides.client_state, Some(&store::CLIENT_STATE[..])),
    ];
    for (side, client) in files {
        let Some(side) = side else { continue };
        match current_table(side.text) {
            Ok((s, v)) => {
                match client {
                    None => store::put_state(&mut table, s),
                    Some(paths) => store::put_client(&mut table, s, paths),
                }
                version = version.max(v);
            }
            Err(e) => {
                let Some(warnings) = warnings.as_deref_mut() else { return Err(e) };
                let error = match &e {
                    Error::Parse(p) => p.message().trim().to_string(),
                    e => e.to_string(),
                };
                warnings.push(Warning { section: side.name.to_string(), error });
            }
        }
    }
    Ok((table, version))
}

/// All or nothing: any value that cannot be read is an error, and so is a file of a newer
/// format. `state`: the text of the state file, if there is one.
pub(crate) fn strict(text: &str, sides: &Sides) -> Result<Config, Error> {
    let (table, version) = tables(text, sides, None)?;
    if version > CURRENT_VERSION {
        return Err(Error::Newer(version));
    }
    let mut c: Config = table.try_into().map_err(Error::Parse)?;
    c.version = CURRENT_VERSION;
    c.normalize();
    c.drop_experiments();
    Ok(c)
}

/// Only a settings file that is no TOML, or names no format, is an error; see
/// [`Config::from_toml_tolerant`]. `state`: the text of the state file, if there is one.
pub(crate) fn tolerant(text: &str, sides: &Sides) -> Result<Loaded<Config>, Error> {
    let mut warnings = Vec::new();
    let (table, version) = tables(text, sides, Some(&mut warnings))?;
    let mut r = Reader { table, warnings };
    let mut c = Config::default();
    r.section("general", &mut c.general);
    r.section("programs", &mut c.programs);
    r.section("display", &mut c.display);
    r.section("monitor", &mut c.monitor);
    r.section("files", &mut c.files);
    r.section("extended", &mut c.extended);
    r.list("my_calls", &mut c.my_calls);
    r.section("texts", &mut c.texts);
    r.map("remote_commands", &mut c.remote_commands);
    r.list("beacons", &mut c.beacons);
    r.list("radio_memories", &mut c.radio_memories);
    r.map("sounds", &mut c.sounds);
    r.map("notifications", &mut c.notifications);
    r.map("experiments", &mut c.experiments);
    r.list("devices", &mut c.devices);
    r.section("windows", &mut c.run.windows);
    r.section("history", &mut c.run.history);
    r.section("templates", &mut c.templates);
    r.section("state", &mut c.run.state);
    c.normalize();
    let error = format!("needs {} = true in [experiments]", Experiment::LendPorts.name());
    let off = c.drop_experiments().into_iter();
    r.warnings.extend(off.map(|section| Warning { section, error: error.clone() }));
    // read as far as this program knows the settings; the caller keeps the file
    let newer = (version > CURRENT_VERSION).then_some(version);
    Ok(Loaded { value: c, warnings: r.warnings, newer })
}

/// A step from a value of the file to one inside it.
enum Seg {
    /// The value of this name of a table.
    Key(String),
    /// The entry of a list that is being taken (the last one of those taken so far); the
    /// number is its place in the file, counted from 1.
    Item(usize),
}

/// Takes values of the file into `root` (the table of a section, or a list) one by one,
/// each only as far as `root` is `valid` with it.
struct Fit<'a> {
    root: Value,
    /// The name of `root` in the warnings.
    label: &'a str,
    valid: &'a dyn Fn(&Value) -> Result<(), toml::de::Error>,
    warnings: &'a mut Vec<Warning>,
}

impl Fit<'_> {
    fn node(&mut self, path: &[Seg]) -> Option<&mut Value> {
        path.iter().try_fold(&mut self.root, |v, seg| match seg {
            Seg::Key(name) => v.get_mut(name.as_str()),
            Seg::Item(_) => v.as_array_mut()?.last_mut(),
        })
    }

    /// Sets the value at `path` (a list gets it as a new last entry) and returns the one
    /// that was there; `None` removes it (from a list: the last entry).
    fn put(&mut self, path: &[Seg], value: Option<Value>) -> Option<Value> {
        let (seg, parent) = path.split_last()?;
        let parent = self.node(parent)?;
        match (seg, value) {
            (Seg::Key(name), Some(v)) => parent.as_table_mut()?.insert(name.clone(), v),
            (Seg::Key(name), None) => parent.as_table_mut()?.remove(name),
            (Seg::Item(_), Some(v)) => {
                parent.as_array_mut()?.push(v);
                None
            }
            (Seg::Item(_), None) => parent.as_array_mut()?.pop(),
        }
    }

    /// Whether `root` can be read with `value` put at `path`; it stays there if so.
    fn fits(&mut self, path: &[Seg], value: Value) -> Result<(), toml::de::Error> {
        let old = self.put(path, Some(value));
        let result = (self.valid)(&self.root);
        if result.is_err() {
            // (the entry added to a list had none before it: it is removed)
            self.put(path, old);
        }
        result
    }

    fn warn(&mut self, path: &[Seg], error: &toml::de::Error) {
        let mut section = self.label.to_string();
        for seg in path {
            match seg {
                Seg::Key(name) => section.extend([".", name]),
                Seg::Item(n) => section.push_str(&format!("[{n}]")),
            }
        }
        self.warnings.push(Warning { section, error: error.message().to_string() });
    }

    /// Takes `value` as the value at `path`. If `root` cannot be read with it, what it is
    /// made of is taken part by part:
    ///
    /// - a table where there is one already (`display.colors`): its values on top of those
    ///   there, the defaults
    /// - a table that is an entry of a list (a device, a saved connection): its values on
    ///   top of an empty entry, or of one with its `type` only where the entry needs one
    /// - a list: its entries
    ///
    /// Anything else, and an entry of a list that cannot be read even without its values
    /// (a device of an unknown `type`), is left out with a warning.
    fn take(&mut self, path: &mut Vec<Seg>, value: Value) {
        let item = matches!(path.last(), Some(Seg::Item(_)));
        let was_table = !item && self.node(path).is_some_and(|v| v.is_table());
        let error = match self.fits(path, value.clone()) {
            Ok(()) => return,
            Err(e) => e,
        };
        match value {
            Value::Table(values) if item || was_table => {
                if item {
                    let kind: Table =
                        values.iter().filter(|(name, _)| *name == "type").map(clone).collect();
                    let empty = [Table::new(), kind]
                        .into_iter()
                        .any(|base| self.fits(path, Value::Table(base)).is_ok());
                    if !empty {
                        return self.warn(path, &error);
                    }
                }
                for (name, v) in values {
                    path.push(Seg::Key(name));
                    if !self.node(path).is_some_and(|have| *have == v) {
                        self.take(path, v);
                    }
                    path.pop();
                }
            }
            Value::Array(items) => {
                if self.fits(path, Value::Array(Vec::new())).is_err() {
                    return self.warn(path, &error);
                }
                for (i, v) in items.into_iter().enumerate() {
                    path.push(Seg::Item(i + 1));
                    self.take(path, v);
                    path.pop();
                }
            }
            _ => self.warn(path, &error),
        }
    }
}

fn clone((name, value): (&String, &Value)) -> (String, Value) {
    (name.clone(), value.clone())
}

struct Reader {
    table: Table,
    warnings: Vec<Warning>,
}

impl Reader {
    fn warn(&mut self, section: impl Into<String>, error: impl std::fmt::Display) {
        self.warnings.push(Warning { section: section.into(), error: error.to_string() });
    }

    /// A section with named values: one that cannot be read keeps its default, the others
    /// are taken; of a list in it, the entries that can be read. A missing section keeps
    /// what `slot` has.
    fn section<T: DeserializeOwned + Serialize + Default>(&mut self, key: &str, slot: &mut T) {
        let defaults = Table::try_from(T::default()).unwrap_or_default();
        self.entries(key, slot, defaults);
    }

    /// A section of entries by name: one that cannot be read is left out.
    fn map<T: DeserializeOwned>(&mut self, key: &str, slot: &mut T) {
        self.entries(key, slot, Table::new());
    }

    /// The table `key` into `slot`; if it cannot be read as a whole, its entries one by one
    /// on top of `base`.
    fn entries<T: DeserializeOwned>(&mut self, key: &str, slot: &mut T, base: Table) {
        let Some(value) = self.table.remove(key) else { return };
        let error = match value.clone().try_into::<T>() {
            Ok(v) => return *slot = v,
            Err(e) => e,
        };
        let Value::Table(entries) = value else {
            return self.warn(key, error.message());
        };
        let valid = |v: &Value| v.clone().try_into::<T>().map(drop);
        let mut fit = Fit {
            root: Value::Table(base),
            label: key,
            valid: &valid,
            warnings: &mut self.warnings,
        };
        for (name, v) in entries {
            fit.take(&mut vec![Seg::Key(name)], v);
        }
        match fit.root.try_into::<T>() {
            Ok(v) => *slot = v,
            Err(e) => self.warn(key, e.message()),
        }
    }

    /// A list: of an entry that cannot be read as a whole, the values that can be are
    /// taken, the others have their defaults; an entry that cannot be read at all is left
    /// out.
    fn list<T: DeserializeOwned>(&mut self, key: &str, slot: &mut Vec<T>) {
        let Some(value) = self.table.remove(key) else { return };
        let Value::Array(items) = value else {
            return self.warn(key, format!("a list expected, found {}", value.type_str()));
        };
        slot.clear();
        // (each entry in a list of its own: reading it does not read those before it again)
        let valid = |v: &Value| v.clone().try_into::<Vec<T>>().map(drop);
        for (i, item) in items.into_iter().enumerate() {
            let mut fit = Fit {
                root: Value::Array(Vec::new()),
                label: key,
                valid: &valid,
                warnings: &mut self.warnings,
            };
            fit.take(&mut vec![Seg::Item(i + 1)], item);
            if let Ok(mut entry) = fit.root.try_into::<Vec<T>>() {
                slot.append(&mut entry);
            }
        }
    }
}
