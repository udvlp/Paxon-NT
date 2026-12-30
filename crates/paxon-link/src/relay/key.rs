//! The core's key pair for the relay (`<stem>-relay.key` next to the settings, apart from the
//! clients' keys): the core ID a client names at the relay is made of it.

use std::io;
use std::path::{Path, PathBuf};

use paxon_relay::protocol::{CoreId, Identity};

use paxon_base::paths::sibling;

/// The file of the core's key pair for the relay, for the settings file `settings`.
pub fn identity_path(settings: &Path) -> PathBuf {
    sibling(settings, "relay.key")
}

/// The core's key pair for the relay: read, or made and written (readable by the user only).
pub fn identity(settings: &Path) -> io::Result<Identity> {
    let path = identity_path(settings);
    match portable::fs::read_to_string(&path) {
        Ok(text) => {
            let key = proto::Key::from_text(text.trim())
                .ok_or_else(|| io::Error::other(format!("{}: not a key", path.display())))?;
            Ok(Identity::from_seed(*key.as_bytes()))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let me = Identity::generate();
            let text = proto::Key::from_bytes(me.seed()).to_text();
            paxon_base::private::write_private(&path, format!("{text}\n").as_bytes())?;
            Ok(me)
        }
        Err(e) => Err(e),
    }
}

/// The core's ID at the relay if it has a key pair for it already.
pub fn core_id(settings: &Path) -> Option<CoreId> {
    identity_path(settings).exists().then(|| identity(settings).ok()).flatten().map(|i| i.core_id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_identity_is_made_once_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        assert!(core_id(&settings).is_none());
        let id = identity(&settings).unwrap().core_id();
        assert_eq!(core_id(&settings), Some(id));
        assert_eq!(identity(&settings).unwrap().core_id(), id);
    }
}
