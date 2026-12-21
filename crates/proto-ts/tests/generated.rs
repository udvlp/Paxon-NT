//! The generated TypeScript is current, and the golden messages of the Rust side fit its types.

use std::collections::BTreeSet;
use std::path::Path;

use ciborium::Value;
use proto_ts::model::{Model, Ty};
use proto_ts::{Generated, check};

fn here(file: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(file)
}

fn current(file: &str, generated: &Generated) {
    let path = here(file);
    if std::env::var_os("PAXON_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(&path, &generated.text).expect("write");
        return;
    }
    let old = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(
        old == generated.text,
        "{file} is not current: PAXON_BLESS=1 cargo test -p proto-ts --test generated"
    );
}

#[test]
fn the_typescript_is_current() {
    current(proto_ts::PROTOCOL_FILE, &proto_ts::protocol().expect("protocol"));
    current(proto_ts::RELAY_FILE, &proto_ts::relay().expect("relay"));
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

fn value(hex: &str) -> Value {
    ciborium::from_reader(unhex(hex).as_slice()).expect("CBOR")
}

fn decl(model: &Model, name: &str) -> usize {
    model.find(name).unwrap_or_else(|| panic!("{name} not generated"))
}

/// The variants of the union `name`, but Unknown.
fn variants(model: &Model, name: &str) -> BTreeSet<String> {
    match &model.decls[decl(model, name)].ty {
        Ty::Union(m) => m.iter().map(|m| m.variant.clone()).filter(|v| v != "Unknown").collect(),
        _ => panic!("{name} is no union"),
    }
}

fn workspace_file(path: &str) -> String {
    std::fs::read_to_string(here("../..").join(path)).expect("golden file")
}

#[test]
fn the_golden_messages_fit_the_types() {
    let model = proto_ts::protocol().expect("protocol").model;
    let mut seen = BTreeSet::new();
    let mut section = "";
    for line in workspace_file("crates/paxcore/tests/golden_messages.txt").lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = if line == "[commands]" { "Command" } else { "Event" };
            continue;
        }
        if line.is_empty() || line.starts_with('#') || line.starts_with("protocol") {
            continue;
        }
        let v = value(line);
        let variant = check::variant(&model, decl(&model, section), &v)
            .unwrap_or_else(|e| panic!("{section} {line}: {e}"));
        seen.insert(format!("{section}::{variant}"));
    }
    for union in ["Command", "Event"] {
        let missing: Vec<String> = variants(&model, union)
            .into_iter()
            .filter(|v| !seen.contains(&format!("{union}::{v}")))
            .collect();
        assert!(missing.is_empty(), "{union}: no golden message of {missing:?}");
    }

    // the envelopes of proto's golden file carry a number for the command and event
    for line in workspace_file("crates/proto/tests/golden.txt").lines() {
        let Some((name, hex)) = line.split_once(' ') else { continue };
        let ty = match name {
            "hello" => Ty::Ref(decl(&model, "Hello"), Vec::new()),
            n if n.starts_with("to-core-") => Ty::Ref(decl(&model, "ToCore"), vec![Ty::Number]),
            n if n.starts_with("to-client-") => Ty::Ref(decl(&model, "ToClient"), vec![Ty::Number]),
            _ => continue,
        };
        check::check(&model, &ty, &value(hex)).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn the_golden_relay_messages_fit_the_types() {
    let model = proto_ts::relay().expect("relay").model;
    let mut seen = BTreeSet::new();
    for line in workspace_file("crates/paxon-relay/tests/golden.txt").lines() {
        let Some((name, hex)) = line.split_once(' ') else { continue };
        let union = match name {
            n if n.starts_with("to-relay-") => "ToRelay",
            n if n.starts_with("from-relay-") => "FromRelay",
            _ => continue,
        };
        let variant = check::variant(&model, decl(&model, union), &value(hex))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        seen.insert(format!("{union}::{variant}"));
    }
    for union in ["ToRelay", "FromRelay"] {
        let missing: Vec<String> = variants(&model, union)
            .into_iter()
            .filter(|v| !seen.contains(&format!("{union}::{v}")))
            .collect();
        assert!(missing.is_empty(), "{union}: no golden message of {missing:?}");
    }
}

/// The checker finds what does not fit: a missing field, one too many, a wrong tag.
#[test]
fn the_check_refuses_what_does_not_fit() {
    let model = proto_ts::protocol().expect("protocol").model;
    let command = Ty::Ref(decl(&model, "Command"), Vec::new());
    let map = |pairs: Vec<(&str, Value)>| {
        Value::Map(pairs.into_iter().map(|(k, v)| (Value::Text(k.into()), v)).collect())
    };
    let ok =
        map(vec![("t", Value::Text("Disconnect".into())), ("channel", Value::Integer(3.into()))]);
    check::check(&model, &command, &ok).expect("fits");
    for bad in [
        map(vec![("t", Value::Text("Disconnect".into()))]),
        map(vec![
            ("t", Value::Text("Disconnect".into())),
            ("channel", Value::Integer(3.into())),
            ("more", Value::Bool(true)),
        ]),
        map(vec![("t", Value::Text("Disconnect".into())), ("channel", Value::Text("3".into()))]),
        map(vec![("t", Value::Text("Nothing".into()))]),
    ] {
        assert!(check::check(&model, &command, &bad).is_err(), "{bad:?}");
    }
}
