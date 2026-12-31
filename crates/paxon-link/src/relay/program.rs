//! The program as it names itself to a relay (`paxon_relay::protocol::Program`), the window as
//! well as the core.

use paxon_base::version::{NAME, RELEASE};
use paxon_relay::protocol::{Bound, BuildKey, CoreId, Program, Ticket, ToRelay, VERSION};

/// The key of the release builds, given by the release workflow (`PAXON_BUILD_KEY`, 64
/// hexadecimal digits); a build of anybody else has none.
const BUILD_KEY: Option<&str> = option_env!("PAXON_BUILD_KEY");

/// This program for the login or connection `bound`.
pub fn program(bound: Bound<'_>) -> Program {
    let key = BUILD_KEY.and_then(BuildKey::parse);
    Program::new(NAME, RELEASE, key.as_ref(), bound)
}

/// The first message of a client with `key` that asks a relay for `core`.
pub fn connect(core: &CoreId, key: &proto::Key) -> ToRelay {
    let ticket = Ticket::of(key.as_bytes());
    let program = Some(program(Bound::Connect { core, ticket: &ticket }));
    ToRelay::Connect { version: VERSION, ticket, program }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_names_its_program() {
        let core = paxon_relay::protocol::Identity::from_seed([1; 32]).core_id();
        let key = proto::Key::from_bytes([2; 32]);
        let ToRelay::Connect { ticket, program: Some(p), .. } = connect(&core, &key) else {
            panic!("no program");
        };
        assert_eq!(ticket, Ticket::of(&[2; 32]));
        assert_eq!((p.name.as_str(), p.version.as_str()), ("Paxon NT", env!("CARGO_PKG_VERSION")));
        // only the release workflow gives a key
        assert_eq!(p.seal.is_some(), BUILD_KEY.and_then(BuildKey::parse).is_some());
    }
}
