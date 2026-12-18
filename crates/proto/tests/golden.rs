//! The bytes of the protocol's own parts (preludes, frames, [`Hello`], the envelopes) are the
//! recorded ones (`tests/golden.txt`); every recorded line must still be read. The commands
//! and events inside are recorded by `crates/paxcore/tests/wire.rs`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use proto::frame::frame;
use proto::{Hello, Prelude, Role, ToClient, ToCore, decode, encode};

fn golden_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden.txt")
}

const HEADER: &str = "\
# The parts of the protocol of crates/proto as bytes in hex (name, bytes). Every line must
# still be read by the current code; one that is not is a change an older peer cannot follow
# (raise proto::VERSION). Rewritten by: PAXON_BLESS=1 cargo test -p proto --test golden
";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

fn hello() -> Hello {
    Hello { program: "4.0.4034".into(), name: "shack".into(), knows: vec!["Snapshot".into()] }
}

/// The samples: name, bytes.
fn samples() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("prelude-core", Prelude::new(Role::Core).to_bytes().to_vec()),
        ("prelude-desktop", Prelude::new(Role::Desktop).to_bytes().to_vec()),
        ("prelude-app", Prelude::new(Role::App).to_bytes().to_vec()),
        ("frame", frame(b"laptop")),
        ("hello", encode(&hello())),
        ("to-core-command", encode(&ToCore::Command { command: 7u32 })),
        ("to-core-heartbeat", encode(&ToCore::<u32>::Heartbeat)),
        ("to-client-event", encode(&ToClient::Event { seq: 1 << 40, event: 7u32 })),
        ("to-client-heartbeat", encode(&ToClient::<u32>::Heartbeat)),
    ]
}

/// A recorded line read with the current code: Err if it is not.
fn read(name: &str, bytes: &[u8]) -> Result<(), String> {
    let known = match name {
        n if n.starts_with("prelude-") => {
            let b: [u8; 8] = bytes.try_into().map_err(|_| "length".to_string())?;
            Prelude::parse(&b).map(|_| true).map_err(|e| e.to_string())?
        }
        "frame" => proto::frame::read_frame(&mut &bytes[..]).is_ok(),
        "hello" => decode::<Hello>(bytes).is_ok(),
        n if n.starts_with("to-core-") => {
            decode::<ToCore<u32>>(bytes).map_err(|e| e.to_string())? != ToCore::Unknown
        }
        n if n.starts_with("to-client-") => {
            decode::<ToClient<u32>>(bytes).map_err(|e| e.to_string())? != ToClient::Unknown
        }
        _ => return Ok(()),
    };
    if known { Ok(()) } else { Err("not known".into()) }
}

fn record() -> String {
    let mut out = format!("{HEADER}protocol {}\n\n", proto::VERSION);
    for (name, bytes) in samples() {
        writeln!(out, "{name} {}", hex(&bytes)).unwrap();
    }
    out
}

#[test]
fn the_parts_are_the_recorded_ones() {
    let now = record();
    if std::env::var_os("PAXON_BLESS").is_some() {
        std::fs::write(golden_file(), &now).unwrap();
        return;
    }
    let recorded = std::fs::read_to_string(golden_file()).expect("tests/golden.txt");
    let recorded = recorded.replace("\r\n", "\n");
    let protocol = format!("protocol {}", proto::VERSION);
    assert!(
        recorded.lines().any(|l| l == protocol),
        "recorded for another protocol version: PAXON_BLESS=1 records {protocol}"
    );
    for line in recorded
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with(['#']) && !l.starts_with("protocol "))
    {
        let (name, bytes) = line.split_once(' ').expect("name and bytes");
        if let Err(e) = read(name, &unhex(bytes)) {
            panic!("{name}: no longer read ({e}); raise proto::VERSION");
        }
    }
    assert!(
        recorded == now,
        "the parts are encoded otherwise than recorded, but the recorded ones are still read: \
         a compatible change; PAXON_BLESS=1 records it"
    );
}
