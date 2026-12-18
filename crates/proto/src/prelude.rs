//! The 8 bytes before everything else, in clear text and fixed for every protocol version, so
//! that a later change of encryption or encoding is still recognised.

use crate::{Error, VERSION};

pub const MAGIC: [u8; 4] = *b"PXNT";
pub const PRELUDE_LEN: usize = 8;

/// Who speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Core,
    /// The program's window.
    Desktop,
    /// The mobile app: one protocol version apart is allowed (see [`session_version`]).
    App,
}

impl Role {
    fn code(self) -> u16 {
        match self {
            Role::Core => 0,
            Role::Desktop => 1,
            Role::App => 2,
        }
    }

    fn from_code(code: u16) -> Option<Role> {
        Some(match code {
            0 => Role::Core,
            1 => Role::Desktop,
            2 => Role::App,
            _ => return None,
        })
    }
}

/// `PXNT`, the protocol version (u16 BE), the role (u16 BE).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prelude {
    pub version: u16,
    pub role: Role,
}

impl Prelude {
    /// This program's prelude.
    pub fn new(role: Role) -> Prelude {
        Prelude { version: VERSION, role }
    }

    pub fn to_bytes(self) -> [u8; PRELUDE_LEN] {
        let mut b = [0; PRELUDE_LEN];
        b[..4].copy_from_slice(&MAGIC);
        b[4..6].copy_from_slice(&self.version.to_be_bytes());
        b[6..].copy_from_slice(&self.role.code().to_be_bytes());
        b
    }

    pub fn parse(b: &[u8; PRELUDE_LEN]) -> Result<Prelude, Error> {
        if b[..4] != MAGIC {
            return Err(Error::NotPaxon);
        }
        let version = u16::from_be_bytes([b[4], b[5]]);
        let role = Role::from_code(u16::from_be_bytes([b[6], b[7]])).ok_or(Error::NotPaxon)?;
        Ok(Prelude { version, role })
    }
}

/// The version a core of version `core` speaks with a client that sent `client`: the same
/// for the window, for the app also one apart (the smaller one); None: refused.
pub fn session_version(core: u16, client: Prelude) -> Option<u16> {
    match client.role {
        Role::Core => None,
        Role::Desktop => (client.version == core).then_some(core),
        Role::App => (client.version.abs_diff(core) <= 1).then_some(client.version.min(core)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prelude_is_eight_fixed_bytes() {
        let p = Prelude { version: 0x0102, role: Role::App };
        assert_eq!(p.to_bytes(), *b"PXNT\x01\x02\x00\x02");
        assert_eq!(Prelude::parse(&p.to_bytes()).unwrap(), p);
        assert!(matches!(Prelude::parse(b"PXNU\x00\x01\x00\x01"), Err(Error::NotPaxon)));
        assert!(matches!(Prelude::parse(b"PXNT\x00\x01\x00\x07"), Err(Error::NotPaxon)));
    }

    #[test]
    fn the_app_may_be_one_version_apart_the_window_not() {
        let desktop = |version| Prelude { version, role: Role::Desktop };
        let app = |version| Prelude { version, role: Role::App };
        assert_eq!(session_version(4, desktop(4)), Some(4));
        assert_eq!(session_version(4, desktop(3)), None);
        assert_eq!(session_version(4, desktop(5)), None);
        assert_eq!(session_version(4, app(3)), Some(3));
        assert_eq!(session_version(4, app(5)), Some(4));
        assert_eq!(session_version(4, app(2)), None);
        assert_eq!(session_version(4, Prelude { version: 4, role: Role::Core }), None);
    }
}
