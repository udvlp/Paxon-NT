//! The guide for PaxNet without a desktop (`PAXNET.md`, `PAXNET.de.md`) and its examples: the
//! core takes every example as it is, and the tables have every key there is, and no other.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use config::{Device, DeviceKind};
use paxon_engine::check;

const GUIDES: [&str; 2] = ["PAXNET.md", "PAXNET.de.md"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn guide(name: &str) -> String {
    std::fs::read_to_string(root().join(name)).unwrap()
}

#[test]
fn the_examples_are_right() {
    let mut names = Vec::new();
    for file in std::fs::read_dir(root().join("packaging/examples")).unwrap() {
        let file = file.unwrap().path();
        let (config, found) = check::check_file(&file).unwrap();
        assert_eq!(found, Vec::<String>::new(), "{}", file.display());
        assert!(config.runs_paxnet(), "{}", file.display());
        names.push(file.file_name().unwrap().to_string_lossy().into_owned());
    }
    assert_eq!(names.len(), 3);
    for g in GUIDES {
        let text = guide(g);
        assert!(names.iter().all(|n| text.contains(&format!("| `{n}` |"))), "{g}");
    }
}

/// The keys in the first column of the tables, by the types of the heading above them.
fn tables(text: &str) -> BTreeMap<String, BTreeSet<String>> {
    let code = |s: &str| s.split('`').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>();
    let mut all: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut types = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') {
            types = if line.starts_with("### `") { code(line) } else { Vec::new() };
        } else if let Some(row) = line.strip_prefix("| `") {
            let keys = code(&format!("`{}", row.split(" | ").next().unwrap()));
            // (the table of the signs of a neighbour)
            let is_key =
                |k: &String| k.chars().all(|c| c.is_ascii_lowercase() || "_0123456789".contains(c));
            for t in &types {
                all.entry(t.clone())
                    .or_default()
                    .extend(keys.iter().filter(|k| is_key(k)).cloned());
            }
        }
    }
    all
}

/// Whether PaxNet works on such a device, or is it: it has a table then. (Without a wildcard: a
/// new kind of device has to be entered here, in the list below and in the guides.)
fn has_a_table(kind: &DeviceKind) -> bool {
    match kind {
        DeviceKind::Node(_)
        | DeviceKind::Axudp(_)
        | DeviceKind::AxudpUsers(_)
        | DeviceKind::Axip(_)
        | DeviceKind::Ipkiss(_)
        | DeviceKind::Kiss(_)
        | DeviceKind::Sixpack(_)
        | DeviceKind::Srp(_)
        | DeviceKind::Direwolf(_)
        | DeviceKind::Agwpe(_)
        | DeviceKind::Paxon(_)
        | DeviceKind::Soundmodem(_)
        | DeviceKind::Aatis(_)
        | DeviceKind::Tnc7multi(_)
        | DeviceKind::Pr430(_) => true,
        DeviceKind::Flexnet(_)
        | DeviceKind::HostmodeSerial(_)
        | DeviceKind::Pactor(_)
        | DeviceKind::Addon(_) => false,
    }
}

#[test]
fn the_tables_have_every_key() {
    for g in GUIDES {
        let tables = tables(&guide(g));
        let kinds = [
            DeviceKind::Node(Default::default()),
            DeviceKind::Axudp(Default::default()),
            DeviceKind::AxudpUsers(Default::default()),
            DeviceKind::Axip(Default::default()),
            DeviceKind::Ipkiss(Default::default()),
            DeviceKind::Kiss(Default::default()),
            DeviceKind::Sixpack(Default::default()),
            DeviceKind::Srp(Default::default()),
            DeviceKind::Direwolf(Default::default()),
            DeviceKind::Agwpe(Default::default()),
            DeviceKind::Paxon(Default::default()),
            DeviceKind::Soundmodem(Default::default()),
            DeviceKind::Tnc7multi(Default::default()),
            DeviceKind::Pr430(Default::default()),
        ];
        for kind in kinds {
            assert!(has_a_table(&kind));
            let d = Device::new(kind);
            let written = toml::Table::try_from(&d).unwrap();
            let name = written["type"].as_str().unwrap();
            let named = tables.get(name).unwrap_or_else(|| panic!("{g}: no table for {name}"));
            // (the beacons of PaxNet stood there before; the text says so)
            let old = |k: &str| name == "node" && k == "beacons";
            for key in written.keys().filter(|k| *k != "type" && !old(k)) {
                assert!(named.contains(key), "{g}: {name} has no {key}");
            }
        }
        // (keys that are written only when they are set are found the other way round)
        for (name, keys) in &tables {
            let lines: String = keys.iter().map(|k| format!("{k} = 1\n")).collect();
            let text = format!("[[devices]]\ntype = \"{name}\"\n{lines}");
            assert_eq!(config::unknown_keys(&text).unwrap(), Vec::<String>::new(), "{g}: {name}");
        }
        assert_eq!(tables.len(), 15, "{g}");
    }
}

#[test]
fn the_table_of_the_beacons_has_every_key() {
    let beacon = config::BeaconSettings { call: "DG1FAZ".into(), ..Default::default() };
    has_every_key(["Each `[[beacons]]`", "Jedes `[[beacons]]`"], &beacon);
}

#[test]
fn the_table_of_the_servers_for_programs_has_every_key() {
    let server = config::ProgramServer {
        radio: "KISS:COM3:0".into(),
        allowed: vec!["192.168.1.0/24".into()],
        ..Default::default()
    };
    has_every_key(["\n### Other programs\n", "\n### Andere Programme\n"], &server);
}

/// The first table after `head` (English, German) names the keys of `settings`, and no others.
fn has_every_key(head: [&str; 2], settings: &impl serde::Serialize) {
    let written = toml::Table::try_from(settings).unwrap();
    let keys: BTreeSet<&str> = written.keys().map(String::as_str).collect();
    for g in GUIDES {
        let text = guide(g);
        let (_, part) = text.split_once(head[0]).or(text.split_once(head[1])).unwrap();
        let rows =
            part.lines().skip_while(|l| !l.starts_with('|')).take_while(|l| l.starts_with('|'));
        let named: BTreeSet<&str> =
            rows.filter_map(|l| l.strip_prefix("| `")?.split('`').next()).collect();
        assert_eq!(named, keys, "{g}");
    }
}

/// Both guides have the same tables and the same commands.
#[test]
fn the_guides_are_alike() {
    let [en, de] = GUIDES.map(guide);
    assert_eq!(tables(&en), tables(&de));
    let blocks = |text: &str| -> Vec<String> {
        text.split("```").skip(1).step_by(2).map(str::to_string).collect()
    };
    assert_eq!(blocks(&en), blocks(&de));
}
