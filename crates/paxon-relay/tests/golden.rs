//! The bytes of the relay's protocol are the recorded ones (`tests/golden.txt`); every recorded
//! line must still be read. Core and clients of other versions depend on them.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use paxon_relay::protocol::{
    Bound, BuildKey, CoreId, FromRelay, Identity, Program, Reason, SessionId, Ticket, ToRelay,
    VERSION, decode, encode,
};

fn golden_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden.txt")
}

const HEADER: &str = "\
# The relay's protocol (crates/paxon-relay/src/protocol.rs) as bytes in hex (name, bytes), and
# the derived values (core ID, ticket). Every line must still be read by the current code; one
# that is not is a change an older peer cannot follow (raise protocol::VERSION).
# Rewritten by: PAXON_BLESS=1 cargo test -p paxon-relay --test golden
";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

const CLIENT_KEY: [u8; 32] = [0x42; 32];

fn core() -> Identity {
    Identity::from_seed([0x17; 32])
}

fn session() -> SessionId {
    SessionId::from_bytes([0x5a; 16])
}

/// The samples: name, bytes.
fn samples() -> Vec<(&'static str, Vec<u8>)> {
    let me = core();
    let nonce = [0x33; 32];
    let ticket = Ticket::of(&CLIENT_KEY);
    let tickets = vec![ticket.hash()];
    let build = BuildKey::parse(&"66".repeat(32));
    let program = |bound| Program::new("Paxon NT", "4.0.4070", build.as_ref(), bound);
    let (public, id) = (me.public(), me.core_id());
    let login = program(Bound::Login { key: &public, nonce: &nonce });
    let connect = program(Bound::Connect { core: &id, ticket: &ticket });
    vec![
        ("to-relay-login", encode(&me.login(&nonce, tickets.clone(), None))),
        ("to-relay-login-program", encode(&me.login(&nonce, tickets.clone(), Some(login)))),
        ("to-relay-tickets", encode(&ToRelay::Tickets { tickets })),
        ("to-relay-accept", encode(&me.accept(&session(), &nonce))),
        ("to-relay-connect", encode(&ToRelay::Connect { version: VERSION, ticket, program: None })),
        (
            "to-relay-connect-program",
            encode(&ToRelay::Connect { version: VERSION, ticket, program: Some(connect) }),
        ),
        (
            "to-relay-notify",
            encode(&ToRelay::Notify {
                platform: "android".into(),
                token: "device:token".into(),
                payload: vec![1, 2, 3],
            }),
        ),
        ("from-relay-challenge", encode(&FromRelay::Challenge { version: VERSION, nonce })),
        ("from-relay-logged-in", encode(&FromRelay::LoggedIn { max_frame: 65536, push: false })),
        (
            "from-relay-logged-in-push",
            encode(&FromRelay::LoggedIn { max_frame: 65536, push: true }),
        ),
        ("from-relay-push-gone", encode(&FromRelay::PushGone { token: "device:token".into() })),
        ("from-relay-incoming", encode(&FromRelay::Incoming { session: session() })),
        ("from-relay-ready", encode(&FromRelay::Ready { max_frame: 65536 })),
        ("from-relay-refused", encode(&FromRelay::Refused { reason: Reason::Ticket })),
        ("core-id", me.core_id().to_string().into_bytes()),
        ("ticket", Ticket::of(&CLIENT_KEY).as_bytes().to_vec()),
        ("push-key", paxon_relay::protocol::push_key(&CLIENT_KEY).to_vec()),
        ("session-path", paxon_relay::protocol::session_path(&session()).into_bytes()),
    ]
}

/// A recorded line read with the current code: Err if it is not.
fn read(name: &str, bytes: &[u8]) -> Result<(), String> {
    let known = match name {
        n if n.starts_with("to-relay-") => {
            decode::<ToRelay>(bytes).ok_or("does not read")? != ToRelay::Unknown
        }
        n if n.starts_with("from-relay-") => {
            decode::<FromRelay>(bytes).ok_or("does not read")? != FromRelay::Unknown
        }
        "core-id" => {
            std::str::from_utf8(bytes).ok().and_then(|t| t.parse::<CoreId>().ok())
                == Some(core().core_id())
        }
        "ticket" => bytes == Ticket::of(&CLIENT_KEY).as_bytes(),
        "push-key" => bytes == paxon_relay::protocol::push_key(&CLIENT_KEY),
        "session-path" => bytes == paxon_relay::protocol::session_path(&session()).as_bytes(),
        _ => return Err("unknown sample".into()),
    };
    if known { Ok(()) } else { Err("read as something else".into()) }
}

fn render() -> String {
    let mut out = String::from(HEADER);
    writeln!(out, "protocol {VERSION}\n").unwrap();
    for (name, bytes) in samples() {
        writeln!(out, "{name} {}", hex(&bytes)).unwrap();
    }
    out
}

#[test]
fn bytes_are_the_recorded_ones() {
    let path = golden_file();
    let now = render();
    if std::env::var_os("PAXON_BLESS").is_some() {
        std::fs::write(&path, &now).unwrap();
        return;
    }
    let recorded = std::fs::read_to_string(&path).expect("tests/golden.txt (PAXON_BLESS=1)");
    for line in recorded.lines().filter(|l| !l.starts_with('#') && !l.starts_with("protocol")) {
        let Some((name, h)) = line.split_once(' ') else { continue };
        if let Err(e) = read(name, &unhex(h)) {
            panic!("recorded {name} no longer reads: {e}");
        }
    }
    assert_eq!(recorded.replace("\r\n", "\n"), now, "bytes changed; PAXON_BLESS=1 to record");
}

#[test]
fn signatures_of_the_samples_hold() {
    let me = core();
    let nonce = [0x33; 32];
    let ToRelay::Login { key, signature, .. } = me.login(&nonce, Vec::new(), None) else {
        panic!()
    };
    assert!(paxon_relay::protocol::verify_login(&key, &nonce, &signature));
    let ToRelay::Accept { key, signature, .. } = me.accept(&session(), &nonce) else { panic!() };
    assert!(paxon_relay::protocol::verify_session(&key, &session(), &nonce, &signature));
}
