//! The messages of a session in the protocol version its client speaks (K-2).
//!
//! A window speaks the core's protocol version ([`proto::VERSION`]) only. The app comes through
//! the stores at a time of its own, so a core serves it in the version before as well
//! ([`prev::VERSION`]): the types of that version are kept frozen in [`prev`], and the core's
//! session with such an app turns them into the current ones and back at its edge
//! ([`Dialect`]); the core itself sees only [`Current`]. What the version before cannot say
//! does not go to the app; what it sends and has no current meaning is passed over. An app
//! one version ahead speaks the core's version itself.
//!
//! Protocol 1 had no app, so today there is no version before to serve: [`prev::VERSION`] is
//! None and the core refuses an app of protocol 1 like a window.

use serde::Serialize;
use serde::de::DeserializeOwned;

use paxcore::knows::Knows;
use paxcore::{Command, Event};
use paxon_link::messages;
use proto::{ToClient, ToCore};

/// The messages of one protocol version, as a client of it writes and reads them.
pub trait Dialect {
    /// The protocol version.
    const VERSION: u16;
    /// A command as the client sends it.
    type Command: DeserializeOwned;
    /// An event as the client reads it.
    type Event: Serialize + DeserializeOwned;

    /// The client's command as the core's; Err: it has none (why, for the log).
    fn command(command: Self::Command) -> Result<Command, String>;

    /// The core's event as the client's, for a client that names `knows` in its `Hello`; None:
    /// not for this client (its version cannot say it, or it does not know it, K-1).
    fn event(event: Event, knows: &Knows) -> Option<Self::Event>;

    /// A message of the client.
    fn read(bytes: &[u8]) -> Result<ToCore<Self::Command>, proto::Error> {
        proto::decode(bytes)
    }

    /// A message to the client.
    fn write(message: &ToClient<Self::Event>) -> Result<Vec<u8>, proto::Error> {
        proto::try_encode(message)
    }
}

/// The core's own protocol version: the messages as they are.
pub struct Current;

impl Dialect for Current {
    const VERSION: u16 = proto::VERSION;
    type Command = Command;
    type Event = Event;

    fn command(command: Command) -> Result<Command, String> {
        Ok(command)
    }

    fn event(event: Event, knows: &Knows) -> Option<Event> {
        event.known_by(knows).then(|| crate::hidden::for_client(event, knows))
    }

    // the code the client's side has already
    fn read(bytes: &[u8]) -> Result<ToCore<Command>, proto::Error> {
        messages::read_command(bytes)
    }

    fn write(message: &ToClient<Event>) -> Result<Vec<u8>, proto::Error> {
        messages::write_event(message)
    }
}

/// The protocol version before the current one, frozen for the app (K-2).
///
/// Raising [`proto::VERSION`] from N to N+1 keeps N here, in the same change:
/// 1. Copy the types of N that the change touches, and those that carry them, from
///    `paxcore/src/api.rs` (and wherever they live) into this module as they were, with their
///    serde attributes; the others are used from `paxcore` as long as they stay the same.
/// 2. `VERSION = Some(N)` and a `pub struct Prev` with `impl Dialect for Prev` (`VERSION` N,
///    the copied `Command` and `Event`): each command of N as the current one (Err only for
///    one with no meaning any more), each current event as N's (None for one N cannot say),
///    with the `BEYOND` lists of N for `knows`.
/// 3. In `server.rs` (`serve_client`) the arm for N: `session::<prev::Prev>`.
/// 4. Copy `paxcore/tests/golden_messages.txt` to `golden_messages.prev.txt` beside it
///    before blessing the new one, and read it with `Prev` in this module's test
///    `the_dialects_read_their_recorded_messages`. `proto-ts` writes the TypeScript of the
///    current version only; the app keeps that of N.
///
/// With N+2 the types of N go and those of N+1 come.
pub mod prev {
    /// The protocol version kept for apps; None: none (protocol 1 had no app).
    pub const VERSION: Option<u16> = None;
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// From protocol 3 on, the version before is kept for apps (K-2): raising
    /// `proto::VERSION` without it fails here.
    #[test]
    fn the_version_before_is_kept_from_protocol_3_on() {
        if proto::VERSION > 2 {
            assert_eq!(
                prev::VERSION,
                Some(proto::VERSION - 1),
                "a new protocol version keeps the one before for apps: see `dialect::prev`"
            );
        } else {
            assert_eq!(prev::VERSION, None, "protocol 1 had no app");
        }
    }

    /// The messages recorded in paxcore's `file` (the golden file of `D`'s version) as `D`
    /// reads them: each command reaches the core, each event is read.
    fn read_recorded<D: Dialect>(file: &str) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../paxcore/tests").join(file);
        let recorded = std::fs::read_to_string(&path).expect("the recorded messages");
        let protocol = format!("protocol {}", D::VERSION);
        assert!(recorded.lines().any(|l| l == protocol), "{file}: not of {protocol}");
        let mut section = "";
        let (mut commands, mut events) = (0, 0);
        for (no, line) in recorded.lines().enumerate() {
            if line.starts_with('[') {
                section = line;
                continue;
            }
            if line.is_empty() || line.starts_with('#') || line.starts_with("protocol") {
                continue;
            }
            let bytes: Vec<u8> = (0..line.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&line[i..i + 2], 16).unwrap())
                .collect();
            let no = no + 1;
            if section == "[commands]" {
                let command: D::Command = proto::decode(&bytes)
                    .unwrap_or_else(|e| panic!("{file} line {no}: not read ({e})"));
                if let Err(why) = D::command(command) {
                    panic!("{file} line {no}: does not reach the core ({why})");
                }
                commands += 1;
            } else {
                proto::decode::<D::Event>(&bytes)
                    .unwrap_or_else(|e| panic!("{file} line {no}: not read ({e})"));
                events += 1;
            }
        }
        assert!(commands > 0 && events > 0, "{file}: commands and events");
    }

    /// Each dialect reads the messages recorded for its version (the version before: from the
    /// golden file kept when `proto::VERSION` was raised, see [`prev`]).
    #[test]
    fn the_dialects_read_their_recorded_messages() {
        read_recorded::<Current>("golden_messages.txt");
    }

    /// The current version lets every event through to a client that knows it, and an event
    /// beyond the version only to such a client (K-1).
    #[test]
    fn the_current_version_passes_events_by_what_the_client_knows() {
        let event = || Event::Message { text: "hi".into() };
        assert_eq!(Current::event(event(), &Knows::new()), Some(event()));
        let request = paxcore::RequestId(1);
        let beyond = Event::TextKeys { request, channel: paxcore::testing::ch(1), keys: vec![] };
        assert_eq!(Current::event(beyond.clone(), &Knows::new()), None);
        let knows: Knows = ["TextKeys".to_string()].into();
        assert_eq!(Current::event(beyond.clone(), &knows), Some(beyond));
        let command = Command::Snapshot { request: paxcore::RequestId(1) };
        assert_eq!(Current::command(command.clone()), Ok(command));
    }
}
