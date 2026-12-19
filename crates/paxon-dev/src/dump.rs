//! `--dump-proto`: a recording of messages between client and core made readable. The input
//! has one message per line, its CBOR in hex (as `crates/paxcore/tests/golden_messages.txt`
//! has them, the frames' contents after decryption); lines starting with `#`, empty ones,
//! `protocol <n>` and section headers (`[commands]`, `[events]`) are passed on as they are. A
//! section header says what the lines below it are first taken as; each line is also tried
//! as the envelopes of the protocol ([`proto::ToCore`], [`proto::ToClient`]).

use paxcore::{Command, Event};
use proto::{ToClient, ToCore};

/// What a line is read as first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Expect {
    Commands,
    Events,
}

/// The readable text of `input`.
pub fn dump(input: &str) -> String {
    let mut out = String::new();
    let mut expect = Expect::Commands;
    for line in input.lines() {
        let line = line.trim();
        match line {
            "[commands]" => expect = Expect::Commands,
            "[events]" => expect = Expect::Events,
            _ => {}
        }
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with('[')
            || line.starts_with("protocol")
        {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        out.push_str(&message(line, expect));
        out.push('\n');
    }
    out
}

/// One line read as the message it is.
fn message(hex: &str, expect: Expect) -> String {
    let Some(bytes) = from_hex(hex) else {
        return format!("? no hex: {hex}");
    };
    let command = || proto::decode::<Command>(&bytes).ok().map(|c| format!("command {c:#?}"));
    let event = || proto::decode::<Event>(&bytes).ok().map(|e| format!("event {e:#?}"));
    let to_core =
        || proto::decode::<ToCore<Command>>(&bytes).ok().map(|m| format!("to core {m:#?}"));
    let to_client =
        || proto::decode::<ToClient<Event>>(&bytes).ok().map(|m| format!("to client {m:#?}"));
    let readings: [&dyn Fn() -> Option<String>; 4] = match expect {
        Expect::Commands => [&command, &event, &to_core, &to_client],
        Expect::Events => [&event, &command, &to_client, &to_core],
    };
    // a message of a kind this program does not know reads as Unknown: only if nothing else
    let all: Vec<String> = readings.iter().filter_map(|r| r()).collect();
    let known = all.iter().find(|s| !s.contains("Unknown"));
    known.or(all.first()).cloned().unwrap_or_else(|| format!("? not readable: {hex}"))
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use paxcore::RequestId;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn a_recording_is_shown_readable() {
        let command = hex(&proto::encode(&Command::Snapshot { request: RequestId(5) }));
        let event = hex(&proto::encode(&Event::Report { text: "voll".into() }));
        let envelope = hex(&proto::encode(&ToClient::Event {
            seq: 3,
            event: Event::Stopped { restart: false },
        }));
        let input = format!(
            "# a recording\nprotocol 1\n\n[commands]\n{command}\n[events]\n{event}\n{envelope}\nzz\n"
        );
        let out = dump(&input);
        assert!(out.starts_with("# a recording\nprotocol 1\n\n[commands]\n"), "{out}");
        assert!(out.contains("command Snapshot {"), "{out}");
        assert!(out.contains("event Report {") && out.contains("\"voll\""), "{out}");
        assert!(out.contains("to client Event {") && out.contains("seq: 3"), "{out}");
        assert!(out.contains("? no hex: zz"), "{out}");
    }

    /// Every line of the golden file reads as a message.
    #[test]
    fn the_golden_file_reads() {
        let golden = include_str!("../../paxcore/tests/golden_messages.txt");
        let out = dump(golden);
        assert!(!out.contains("? "), "{out}");
    }
}
