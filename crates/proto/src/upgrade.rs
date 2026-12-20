//! The request to update the core: a program of any version asks a core of any version to
//! install the release the program is of (the window on another computer, newer than the
//! core). Like the emergency brake ([`brake`](crate::brake)) these messages never change (each
//! item one message of the transport):
//!
//! 1. The client: a [`Prelude`](crate::Prelude) with the role code [`UPDATE_ROLE`] (`PXNT`, any
//!    version, `FF FE`).
//! 2. The core: [`NONCE_LEN`] random bytes.
//! 3. The client: the name of its key (at most [`MAX_KEY_NAME`] bytes), the version to install
//!    (at most [`MAX_VERSION`] bytes, `MAJOR.MINOR.BUILD`) and the [`proof`] of number and
//!    version with that key ([`PROOF_LEN`] bytes), three messages.
//! 4. The core: one byte, an [`Answer`], followed by the reason in English (empty when it has
//!    started the update); a key it does not know or a proof that does not hold: it closes
//!    without a word.

use blake2::Blake2sMac256;
use blake2::digest::{KeyInit, Mac};

use crate::{Key, MAGIC, PRELUDE_LEN};

pub use crate::brake::{NONCE_LEN, PROOF_LEN};

/// The role code of an update request.
pub const UPDATE_ROLE: u16 = 0xFFFE;
/// The longest key name taken.
pub const MAX_KEY_NAME: usize = 64;
/// The longest version taken.
pub const MAX_VERSION: usize = 32;
/// The longest reason taken.
pub const MAX_REASON: usize = 1024;

const CONTEXT: &[u8] = b"Paxon NT: update the core";

/// The core's answer to an update request whose proof holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The update is under way; the core ends and comes back in the new version.
    Started = 1,
    /// The core runs this version or a newer one.
    NotNewer = 2,
    /// The core cannot install it where it runs (the reason says why).
    NoWay = 3,
    /// Starting the update failed (the reason says why).
    Failed = 4,
}

impl Answer {
    pub fn of(byte: u8) -> Option<Answer> {
        [Answer::Started, Answer::NotNewer, Answer::NoWay, Answer::Failed]
            .into_iter()
            .find(|a| *a as u8 == byte)
    }
}

/// Why a core cannot install the release where it runs ([`Answer::NoWay`]): the reason it
/// sends is one of these texts, fixed like the messages, so that a window of any later version
/// words it in its own language ([`Reason::of`]); a reason it does not know it shows as it came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// It does not run as a service, which would start it again (cores up to 4.0.4039).
    NotAService,
    /// The program of the Linux packages, not running as the system's service.
    PackagesOnlyAsService,
    /// The Windows service of the update helper is missing.
    HelperMissing,
    /// An installation updated by hand (tar.gz, zip) or by its installer on the core's
    /// computer.
    ByHand,
}

impl Reason {
    const ALL: [Reason; 4] =
        [Reason::NotAService, Reason::PackagesOnlyAsService, Reason::HelperMissing, Reason::ByHand];

    /// The text a core sends.
    pub fn text(self) -> &'static str {
        match self {
            Reason::NotAService => "the core does not run as a service, which would start it again",
            Reason::PackagesOnlyAsService => {
                "the core of the packages updates itself only as the system's service \
                 (paxon-core.service); else through the package manager"
            }
            Reason::HelperMissing => {
                "the service PaxonCoreUpdate is missing: set up the service again \
                 (paxon-core --install-service --system)"
            }
            Reason::ByHand => {
                "this installation is updated by hand (tar.gz, zip) or by its installer on the \
                 core's computer"
            }
        }
    }

    /// The reason of the text a core sent.
    pub fn of(text: &str) -> Option<Reason> {
        Reason::ALL.into_iter().find(|r| r.text() == text)
    }
}

/// The reason of [`Answer::NotNewer`]: the version the core runs.
pub fn runs(version: &str) -> String {
    format!("the core runs {version}")
}

/// The version a reason of [`Answer::NotNewer`] names.
pub fn running(reason: &str) -> Option<&str> {
    reason.strip_prefix("the core runs ")
}

/// The prelude of an update request.
pub fn update_prelude() -> [u8; PRELUDE_LEN] {
    let mut b = [0; PRELUDE_LEN];
    b[..4].copy_from_slice(&MAGIC);
    b[6..].copy_from_slice(&UPDATE_ROLE.to_be_bytes());
    b
}

/// Whether `prelude` asks to update the core.
pub fn is_update(prelude: &[u8; PRELUDE_LEN]) -> bool {
    prelude[..4] == MAGIC && prelude[6..] == UPDATE_ROLE.to_be_bytes()
}

/// Whether `version` is one to ask for: `MAJOR.MINOR.BUILD`, decimal numbers.
pub fn is_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    version.len() <= MAX_VERSION
        && parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit()))
}

fn mac(key: &Key, nonce: &[u8; NONCE_LEN], version: &str) -> Blake2sMac256 {
    let mut m = <Blake2sMac256 as KeyInit>::new_from_slice(key.as_bytes()).expect("32 bytes");
    m.update(CONTEXT);
    m.update(nonce);
    m.update(version.as_bytes());
    m
}

/// The proof: keyed BLAKE2s-256 over `CONTEXT`, the core's random number and the version.
pub fn proof(key: &Key, nonce: &[u8; NONCE_LEN], version: &str) -> [u8; PROOF_LEN] {
    mac(key, nonce, version).finalize().into_bytes().into()
}

/// Whether `proof` holds (compared in constant time).
pub fn holds(key: &Key, nonce: &[u8; NONCE_LEN], version: &str, proof: &[u8; PROOF_LEN]) -> bool {
    mac(key, nonce, version).verify_slice(proof).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reasons are read back as cores of 4.0.4039 sent them; an unknown text is none.
    #[test]
    fn the_reasons_are_read_back() {
        for r in Reason::ALL {
            assert_eq!(Reason::of(r.text()), Some(r));
        }
        assert_eq!(
            Reason::of("the core does not run as a service, which would start it again"),
            Some(Reason::NotAService)
        );
        assert_eq!(Reason::of("disk full"), None);
        assert_eq!(running(&runs("4.0.4039")), Some("4.0.4039"));
        assert_eq!(running("disk full"), None);
    }

    /// The bytes are fixed for good: a later program must still update this core.
    #[test]
    fn the_request_is_fixed() {
        assert_eq!(update_prelude(), *b"PXNT\x00\x00\xFF\xFE");
        assert!(is_update(b"PXNT\x00\x07\xFF\xFE"));
        assert!(!is_update(b"PXNT\x00\x01\xFF\xFF"));
        assert_eq!(
            [Answer::Started, Answer::NotNewer, Answer::NoWay, Answer::Failed].map(|a| a as u8),
            [1, 2, 3, 4]
        );
        assert_eq!(Answer::of(3), Some(Answer::NoWay));
        assert_eq!(Answer::of(0), None);
        let key = Key::from_bytes([3; 32]);
        let p = proof(&key, &[7; NONCE_LEN], "4.0.4040");
        let hex: String = p.iter().map(|b| format!("{b:02x}")).collect();
        // (keyed BLAKE2s-256, as Python's hashlib.blake2s computes it)
        assert_eq!(hex, "127fc4de21545230b22a7863eed68678cc2135e010efc1ea7fae831ba528f77c");
        assert!(holds(&key, &[7; NONCE_LEN], "4.0.4040", &p));
        assert!(!holds(&key, &[7; NONCE_LEN], "4.0.4041", &p));
        assert!(!holds(&Key::from_bytes([4; 32]), &[7; NONCE_LEN], "4.0.4040", &p));
    }

    #[test]
    fn only_a_plain_version_is_asked_for() {
        assert!(is_version("4.0.4040"));
        for v in ["4.0", "4.0.4040.1", "v4.0.4040", "4.0.40a0", "4..4040", "4.0.4040 ", ""] {
            assert!(!is_version(v), "{v}");
        }
    }
}
