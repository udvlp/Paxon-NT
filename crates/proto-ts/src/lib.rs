//! The TypeScript types of the protocol between the core and its clients (`proto` and the
//! commands and events of `paxcore`) and of the relay's protocol (`paxon_relay::protocol`), for
//! clients written in TypeScript (Paxon Remote). The messages' types are read from the Rust
//! source as serde writes them (`model`); the constants come from the crates themselves.
//! Prelude, Noise, the pieces of a message and the relay's tickets are not generated: a client
//! writes them by hand (`docs/Core.md` B4).
//!
//! `tests/generated.rs` checks that the files in `ts/` are current (`PAXON_BLESS=1` rewrites
//! them) and that the golden messages of `proto`, `paxcore` and the relay fit the types.

pub mod check;
pub mod emit;
pub mod model;
pub mod source;

use emit::{Const, Value};
use model::{Builder, Model};
use source::Source;

/// The generated file of the protocol between core and clients, in this crate.
pub const PROTOCOL_FILE: &str = "ts/paxon-protocol.ts";
/// The generated file of the relay's protocol.
pub const RELAY_FILE: &str = "ts/paxon-relay.ts";

/// A generated file and the model it was written from.
pub struct Generated {
    pub text: String,
    pub model: Model,
}

/// The crates whose types the messages carry.
const PROTOCOL_CRATES: &[&str] =
    &["proto", "paxcore", "paxtypes", "config", "stationdb", "ax25", "devices", "paxon-addon"];

pub fn protocol() -> Result<Generated, String> {
    let source = Source::load(&source::workspace(), PROTOCOL_CRATES)?;
    let mut b = Builder::new(&source);
    // the names paxcore gives them
    b.name("stationdb", "Entry", "Station");
    b.name("devices", "Reason", "DisconnectReason");
    for root in
        ["proto::Hello", "proto::ToCore", "proto::ToClient", "paxcore::Command", "paxcore::Event"]
    {
        b.root(root)?;
    }
    let model = b.finish()?;
    let doc = |module: &str, name: &str| -> String {
        source.constant(module, name).map(|c| source::doc(&c.attrs)).unwrap_or_default()
    };
    let n = |name: &str, v: usize, module: &str, rust: &str| Const {
        name: name.into(),
        value: Value::Number(v as i64),
        doc: doc(module, rust),
    };
    let role = |r: proto::Role| {
        let b = proto::Prelude::new(r).to_bytes();
        i64::from(u16::from_be_bytes([b[6], b[7]]))
    };
    let mut consts = vec![
        n("VERSION", proto::VERSION.into(), "proto", "VERSION"),
        Const {
            name: "MAGIC".into(),
            value: Value::Bytes(proto::MAGIC.to_vec()),
            doc: "The first 4 bytes of the prelude: `PXNT`.".into(),
        },
        Const {
            name: "PRELUDE_LEN".into(),
            value: Value::Number(proto::PRELUDE_LEN as i64),
            doc: "The prelude: `PXNT`, the protocol version (u16 BE), the role (u16 BE).".into(),
        },
        Const {
            name: "ROLE_CORE".into(),
            value: Value::Number(role(proto::Role::Core)),
            doc: "The roles of the prelude.".into(),
        },
        Const {
            name: "ROLE_DESKTOP".into(),
            value: Value::Number(role(proto::Role::Desktop)),
            doc: String::new(),
        },
        Const {
            name: "ROLE_APP".into(),
            value: Value::Number(role(proto::Role::App)),
            doc: "The mobile app: one protocol version apart is allowed.".into(),
        },
        Const {
            name: "NOISE_PATTERN".into(),
            value: Value::Text(proto::noise::PATTERN.into()),
            doc: doc("proto::noise", "PATTERN"),
        },
        n("NOISE_MAX", proto::noise::NOISE_MAX, "proto::noise", "NOISE_MAX"),
        n("PIECE", proto::noise::PIECE, "proto::noise", "PIECE"),
        n("SHORT_LEN", proto::noise::SHORT_LEN, "proto::noise", "SHORT_LEN"),
        n("MAX_KEY_NAME", proto::stream::MAX_KEY_NAME, "proto::stream", "MAX_KEY_NAME"),
        n("MAX_MESSAGE", proto::stream::MAX_MESSAGE, "proto::stream", "MAX_MESSAGE"),
        n("MORE", proto::stream::MORE.into(), "proto::stream", "MORE"),
        n("LAST", proto::stream::LAST.into(), "proto::stream", "LAST"),
        n("LAST_DEFLATED", proto::stream::LAST_DEFLATED.into(), "proto::stream", "LAST_DEFLATED"),
        n("PIECE_DATA", proto::stream::PIECE_DATA, "proto::stream", "PIECE_DATA"),
        n("DEFAULT_PORT", proto::DEFAULT_PORT.into(), "proto::address", "DEFAULT_PORT"),
        Const {
            name: "WS_PATH".into(),
            value: Value::Text(proto::ws::PATH.into()),
            doc: doc("proto::ws", "PATH"),
        },
        n("MAX_HEAD", proto::ws::MAX_HEAD, "proto::ws", "MAX_HEAD"),
        n("MIN_CHANNELS", paxcore::MIN_CHANNELS, "paxcore::api", "MIN_CHANNELS"),
        n("MAX_CHANNELS", paxcore::MAX_CHANNELS, "paxcore::api", "MAX_CHANNELS"),
    ];
    use paxcore::monitor_flags as m;
    for (name, v) in [
        ("STATUS", m::STATUS),
        ("INFORMATION", m::INFORMATION),
        ("INFORMATION_CONTENT", m::INFORMATION_CONTENT),
        ("UNPROTO", m::UNPROTO),
        ("LOCAL", m::LOCAL),
        ("INFORMATION_BINARY", m::INFORMATION_BINARY),
        ("PORT", m::PORT),
        ("ENABLED", m::ENABLED),
        ("DEFAULT", m::DEFAULT),
    ] {
        let mut d = doc("paxcore::api::monitor", name);
        if name == "STATUS" {
            d = format!(
                "The flags of `Settings.monitor`.{}{d}",
                if d.is_empty() { "" } else { "\n\n" }
            );
        }
        consts.push(Const {
            name: format!("MONITOR_{name}"),
            value: Value::Number(v.into()),
            doc: d,
        });
    }
    let header = "The protocol between the Paxon NT core and its clients: the constants and the \
types of the messages, generated from the Rust source by crates/proto-ts. Do not edit; \
rewritten by: PAXON_BLESS=1 cargo test -p proto-ts --test generated";
    let text = emit::file(&format!("{}\n\n{}", wrap(header), wrap(WIRE)), &consts, &model);
    Ok(Generated { text, model })
}

pub fn relay() -> Result<Generated, String> {
    let source = Source::load(&source::workspace(), &["paxon-relay"])?;
    let mut b = Builder::new(&source);
    b.name("paxon_relay", "Reason", "RefusalReason");
    for root in ["paxon_relay::protocol::ToRelay", "paxon_relay::protocol::FromRelay"] {
        b.root(root)?;
    }
    let model = b.finish()?;
    use paxon_relay::protocol as p;
    let doc = |module: &str, name: &str| -> String {
        source.constant(module, name).map(|c| source::doc(&c.attrs)).unwrap_or_default()
    };
    let id = p::CoreId::of(&[0; 32]);
    let connect = p::connect_path(&id).trim_end_matches(&id.to_string()).to_string();
    let mut consts = vec![
        Const {
            name: "VERSION".into(),
            value: Value::Number(p::VERSION.into()),
            doc: doc("paxon_relay::protocol", "VERSION"),
        },
        Const {
            name: "MAX_FRAME".into(),
            value: Value::Number(p::MAX_FRAME as i64),
            doc: doc("paxon_relay::protocol", "MAX_FRAME"),
        },
        Const {
            name: "CORE_PATH".into(),
            value: Value::Text(p::CORE_PATH.into()),
            doc: doc("paxon_relay::protocol", "CORE_PATH"),
        },
        Const {
            name: "CONNECT_PATH".into(),
            value: Value::Text(connect),
            doc: "The path a client connects to, followed by the core ID.".into(),
        },
    ];
    for (name, v) in [
        ("PEER_GONE", p::close::PEER_GONE),
        ("IDLE", p::close::IDLE),
        ("QUOTA", p::close::QUOTA),
        ("REVOKED", p::close::REVOKED),
        ("REPLACED", p::close::REPLACED),
        ("PROTOCOL", p::close::PROTOCOL),
    ] {
        let mut d = doc("paxon_relay::protocol::close", name);
        if name == "PEER_GONE" {
            d = format!("Close codes of the relay (WebSocket close frames).\n\n{d}");
        }
        consts.push(Const {
            name: format!("CLOSE_{name}"),
            value: Value::Number(v.into()),
            doc: d,
        });
    }
    let header = "The protocol of the Paxon relay: the constants and the types of the messages, \
generated from the Rust source by crates/proto-ts. Do not edit; rewritten by: PAXON_BLESS=1 \
cargo test -p proto-ts --test generated";
    let text = emit::file(&format!("{}\n\n{}", wrap(header), wrap(WIRE)), &consts, &model);
    Ok(Generated { text, model })
}

/// How the types are on the wire (the header of both files).
const WIRE: &str = "Each message is a CBOR map. An enum of the Rust side is a union tagged by \
the field `t` (or `type`), or a string where it has no data. A field with `?` may be missing \
(not written when empty, read with its default when missing); `| null` is a Rust Option, \
written as null. Integers stay below 2^53. A newer peer may send a `t` (or a name of an enum \
that has an Unknown variant) that is not listed here: it counts as Unknown and is passed over, \
as the Rust side does.";

/// `text` wrapped at 95 columns.
fn wrap(text: &str) -> String {
    let mut out = String::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + word.len() > 92 {
            out.push_str(&line);
            out.push('\n');
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    out.push_str(&line);
    out
}
