//! Whether a session is one of Paxon's. The relay cannot read what passes, but the first message
//! of each side is in clear text: the prelude of `proto` (`PXNT`, protocol version, role), fixed
//! for every version of the protocol. Other software that uses the relay for data of its own does
//! not begin so; one that imitates the prelude is not told apart.

use std::sync::atomic::{AtomicBool, Ordering};

/// How every connection of Paxon begins (`proto::MAGIC`).
pub const MAGIC: [u8; 4] = *b"PXNT";
/// The length of the prelude (`proto::PRELUDE_LEN`).
const PRELUDE_LEN: usize = 8;
/// The roles of a window and of the app: the core answers them with a prelude of its own, other
/// requests (an update of the core) with something else.
const CLIENTS: [u16; 2] = [1, 2];

/// The role in the prelude `message` begins with; None: it is none.
fn role(message: &[u8]) -> Option<u16> {
    let prelude = message.get(..PRELUDE_LEN).filter(|p| p.starts_with(&MAGIC))?;
    Some(u16::from_be_bytes([prelude[6], prelude[7]]))
}

/// How the two sides of a session began.
#[derive(Default)]
pub struct Opening {
    /// The client began with a prelude.
    client: AtomicBool,
    /// The core is to answer with one.
    answer: AtomicBool,
    foreign: AtomicBool,
}

impl Opening {
    /// The first message of the client or of the core. True: it is the one that shows that the
    /// session is not Paxon's (told once per session).
    pub fn first(&self, from_client: bool, message: &[u8]) -> bool {
        let role = role(message);
        let fits = if from_client {
            self.client.store(role.is_some(), Ordering::Relaxed);
            self.answer.store(role.is_some_and(|r| CLIENTS.contains(&r)), Ordering::Relaxed);
            role.is_some()
        } else {
            // the client always speaks first
            self.client.load(Ordering::Relaxed)
                && (role.is_some() || !self.answer.load(Ordering::Relaxed))
        };
        !fits && self.foreign()
    }

    /// The session is not Paxon's; true the first time.
    pub fn foreign(&self) -> bool {
        !self.foreign.swap(true, Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use proto::{Prelude, Role, upgrade};

    use super::*;

    fn prelude(role: Role) -> Vec<u8> {
        Prelude::new(role).to_bytes().to_vec()
    }

    #[test]
    fn the_prelude_is_that_of_the_protocol() {
        assert_eq!((MAGIC, PRELUDE_LEN), (proto::MAGIC, proto::PRELUDE_LEN));
        assert_eq!(role(&prelude(Role::Core)), Some(0));
        assert_eq!([Role::Desktop, Role::App].map(|r| role(&prelude(r)).unwrap()), CLIENTS);
    }

    #[test]
    fn sessions_of_paxon_are_not_foreign() {
        for client in [Role::Desktop, Role::App] {
            let o = Opening::default();
            assert!(!o.first(true, &prelude(client)));
            assert!(!o.first(false, &prelude(Role::Core)));
        }
        // an update request: the core answers with a random number
        let o = Opening::default();
        assert!(!o.first(true, &upgrade::update_prelude()));
        assert!(!o.first(false, &[7; 32]));
    }

    #[test]
    fn others_are_told_once() {
        // the client is another program, whatever the other side says
        let o = Opening::default();
        assert!(o.first(true, b"SSH-2.0-OpenSSH_9.9\r\n"));
        assert!(!o.first(false, b"SSH-2.0-OpenSSH_9.9\r\n"));
        // only the core's side is
        let o = Opening::default();
        assert!(!o.first(true, &prelude(Role::Desktop)));
        assert!(o.first(false, b"HTTP/1.1 200 OK"));
        // the core speaks first; an empty or cut message
        assert!(Opening::default().first(false, &prelude(Role::Core)));
        assert!(Opening::default().first(true, b""));
        assert!(Opening::default().first(true, b"PXNT"));
    }
}
