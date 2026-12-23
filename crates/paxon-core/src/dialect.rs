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
//! Today the version before is 2, which knew no AGWPE device ([`prev::Prev`]).

use serde::Serialize;
use serde::de::DeserializeOwned;

use paxcore::knows::Knows;
use paxcore::{Command, Event};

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
        event.known_by(knows).then_some(event)
    }
}

/// The commands a core names in its `Hello`: those beyond its protocol version and, for an app
/// in the version before, those beyond that one (K-1).
pub fn commands_known() -> Vec<String> {
    let mut known = paxcore::knows::knows(Command::BEYOND);
    known.extend(paxcore::knows::knows(prev::COMMANDS_BEYOND));
    known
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
///    with the `BEYOND` lists of N ([`COMMANDS_BEYOND`](prev::COMMANDS_BEYOND),
///    [`EVENTS_BEYOND`](prev::EVENTS_BEYOND)) for `knows`; `paxcore::knows` then starts with
///    empty ones.
/// 3. In `server.rs` (`serve_client`) the arm for N: `session::<prev::Prev>`.
/// 4. Copy `paxcore/tests/golden_messages.txt` to `golden_messages.prev.txt` beside it
///    before blessing the new one, and read it with `Prev` in this module's test
///    `the_dialects_read_their_recorded_messages`. `proto-ts` writes the TypeScript of the
///    current version only; the app keeps that of N.
///
/// With N+2 the types of N go and those of N+1 come.
///
/// Protocol 2 differs from 3 in one thing only: 3 has the device `config::DeviceKind::Agwpe`,
/// which a command carries ([`Command::AddPort`]) and no event does. So every message of 2 is
/// one of 3 as it is, and no type is copied; `golden_messages.prev.txt` holds that.
pub mod prev {
    use super::{Command, Dialect, Event, Knows};

    /// The protocol version kept for apps; None: none.
    pub const VERSION: Option<u16> = Some(Prev::VERSION);

    /// The commands added to protocol 2 after its first release, which a core names in its
    /// `Hello` (an app of 2 sends them only then).
    pub const COMMANDS_BEYOND: &[&str] = &["KeepRunning", "SendTextKey", "TextKeys"];

    /// The events added to protocol 2 after its first release, for an app that names them.
    pub const EVENTS_BEYOND: &[&str] = &["UpdateProgram", "CoreState", "TextKeys"];

    /// Protocol 2 (Paxon NT 4.0.4037 to 4.0.4047).
    pub struct Prev;

    impl Dialect for Prev {
        const VERSION: u16 = 2;
        type Command = Command;
        type Event = Event;

        fn command(command: Command) -> Result<Command, String> {
            Ok(command)
        }

        fn event(event: Event, knows: &Knows) -> Option<Event> {
            let tag = event.tag();
            let known = !EVENTS_BEYOND.contains(&tag) || knows.contains(tag);
            (known && event.known_by(knows)).then_some(event)
        }
    }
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
        read_recorded::<prev::Prev>("golden_messages.prev.txt");
    }

    /// Both versions let every event of theirs through, and an event beyond the version only
    /// to a client that knows it (K-1): what came into protocol 2 later is a part of 3. The core
    /// names the later commands of 2 for an app that still speaks it.
    #[test]
    fn the_current_version_passes_events_by_what_the_client_knows() {
        let event = || Event::Message { text: "hi".into() };
        assert_eq!(Current::event(event(), &Knows::new()), Some(event()));
        let request = paxcore::RequestId(1);
        let beyond = Event::TextKeys { request, channel: paxcore::testing::ch(1), keys: vec![] };
        assert_eq!(Current::event(beyond.clone(), &Knows::new()), Some(beyond.clone()));
        assert_eq!(prev::Prev::event(event(), &Knows::new()), Some(event()));
        assert_eq!(prev::Prev::event(beyond.clone(), &Knows::new()), None);
        let knows: Knows = ["TextKeys".to_string()].into();
        assert_eq!(prev::Prev::event(beyond.clone(), &knows), Some(beyond));
        assert!(prev::COMMANDS_BEYOND.iter().all(|c| commands_known().iter().any(|k| k == c)));
        let command = Command::Snapshot { request: paxcore::RequestId(1) };
        assert_eq!(Current::command(command.clone()), Ok(command));
    }
}
