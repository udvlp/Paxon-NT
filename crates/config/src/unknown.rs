//! The keys of a settings file that mean nothing to this program: mistyped ones, which
//! reading passes over without a word.

use toml::{Table, Value};

use crate::Error;
use crate::load::current_table;
use crate::settings::Config;

/// A step to a value: a key of a table, or the entry of a list with its `type` and its place
/// (counted from 1).
#[derive(Clone)]
enum Step {
    Key(String),
    Item(usize, Option<Value>),
}

/// The keys of the settings file `text` no setting has, named as in a [`crate::Warning`]
/// (`devices[2].baudrat`).
///
/// A key means nothing if a bool and a text can both be read as its value: no setting takes
/// both. Each is tried alone, so that other values that cannot be read do not matter.
pub fn unknown_keys(text: &str) -> Result<Vec<String>, Error> {
    let (table, _) = current_table(text)?;
    let mut found = Vec::new();
    look(&table, &mut Vec::new(), &mut found);
    Ok(found)
}

fn look(table: &Table, path: &mut Vec<Step>, found: &mut Vec<String>) {
    // (an entry of an unknown type has no keys to compare with: reading it warns)
    if !path.is_empty() && !reads(path, Value::Table(Table::new())) {
        return;
    }
    for (key, value) in table {
        if key == "type" && matches!(path.last(), Some(Step::Item(..))) {
            continue;
        }
        path.push(Step::Key(key.clone()));
        if reads(path, Value::Boolean(true)) && reads(path, Value::String("?".into())) {
            found.push(name(path));
        } else {
            match value {
                Value::Table(t) => look(t, path, found),
                Value::Array(list) => {
                    for (i, entry) in list.iter().enumerate() {
                        let Value::Table(t) = entry else { continue };
                        path.push(Step::Item(i + 1, t.get("type").cloned()));
                        look(t, path, found);
                        path.pop();
                    }
                }
                _ => {}
            }
        }
        path.pop();
    }
}

/// Whether settings with nothing but `value` at `path` can be read.
fn reads(path: &[Step], value: Value) -> bool {
    let whole = path.iter().rev().fold(value, |inner, step| match step {
        Step::Key(key) => Value::Table(Table::from_iter([(key.clone(), inner)])),
        Step::Item(_, kind) => {
            let mut entry = match inner {
                Value::Table(t) => t,
                _ => Table::new(),
            };
            if let Some(kind) = kind {
                entry.insert("type".into(), kind.clone());
            }
            Value::Array(vec![Value::Table(entry)])
        }
    });
    whole.try_into::<Config>().is_ok()
}

fn name(path: &[Step]) -> String {
    let mut s = String::new();
    for step in path {
        match step {
            Step::Key(key) if s.is_empty() => s.push_str(key),
            Step::Key(key) => s.extend([".", key]),
            Step::Item(n, _) => s.push_str(&format!("[{n}]")),
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistyped_keys() {
        let text = r#"
            version = 1
            generel = 1
            [general]
            language = "en"
            listen = "0.0.0.0"
            update_check = true
            sprache = "de"
            [remote_commands]
            nonsense = false
            [[my_calls]]
            call = "DL1ABC"
            ssid = [1]
            [[devices]]
            type = "kiss"
            port = "COM3"
            baudrat = 9600
            kiss_init = "x"
            kiss_checksum = "nonsense"
            kiss_ack = true
            disabled = true
            [[devices]]
            type = "node"
            sysop_pasword = "x"
            [[devices]]
            type = "teapot"
            handle = 1
            [[devices]]
            type = "soundmodem"
            civ = { address = 1, adress = 2 }
        "#;
        let expected = [
            "devices[1].baudrat",
            "devices[2].sysop_pasword",
            "devices[4].civ.adress",
            "general.sprache",
            "generel",
            "my_calls[1].ssid",
        ];
        let mut found = unknown_keys(text).unwrap();
        found.retain(|k| !k.starts_with("remote_commands"));
        assert_eq!(found, expected);
    }

    /// Whatever the program writes it knows.
    #[test]
    fn a_written_file_has_none() {
        let mut c = Config::default();
        c.general.relay = "wss://relay.example".into();
        c.devices = vec![
            crate::Device {
                kind: crate::DeviceKind::Node(Default::default()),
                disabled: true,
                lent: false,
                saved_connections: vec![Default::default()],
            },
            crate::Device {
                kind: crate::DeviceKind::Soundmodem(Default::default()),
                disabled: false,
                lent: true,
                saved_connections: vec![],
            },
            crate::Device::new(crate::DeviceKind::Addon(Default::default())),
        ];
        assert_eq!(unknown_keys(&c.to_toml().unwrap()).unwrap(), Vec::<String>::new());
    }
}
