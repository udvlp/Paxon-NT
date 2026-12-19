//! The emergency brake: a program of any version ends the core it started on this computer,
//! whatever protocol version that core speaks (an old core still running after an update).
//! These messages never change (each item one message of the transport):
//!
//! 1. The client: a [`Prelude`](crate::Prelude) with the role code [`STOP_ROLE`] (`PXNT`, any
//!    version, `FF FF`).
//! 2. The core: [`NONCE_LEN`] random bytes.
//! 3. The client: [`proof`] of them with the core's key named [`STOP_KEY`] (32 bytes).
//! 4. The core: [`AGREED`] (one byte) if the proof holds, then it ends as
//!    `Shutdown { keep_links: true }` does; otherwise it closes without a word.

use blake2::Blake2sMac256;
use blake2::digest::{KeyInit, Mac};

use crate::{Key, MAGIC, PRELUDE_LEN};

/// The role code of a stop request.
pub const STOP_ROLE: u16 = 0xFFFF;
/// The name of the key a stop request is proved with (the one in the lock file).
pub const STOP_KEY: &str = "local";
/// The length of the core's random number.
pub const NONCE_LEN: usize = 32;
/// The length of a proof.
pub const PROOF_LEN: usize = 32;
/// The core's answer to a proof that holds.
pub const AGREED: u8 = 1;

const CONTEXT: &[u8] = b"Paxon NT: stop the core";

/// The prelude of a stop request.
pub fn stop_prelude() -> [u8; PRELUDE_LEN] {
    let mut b = [0; PRELUDE_LEN];
    b[..4].copy_from_slice(&MAGIC);
    b[6..].copy_from_slice(&STOP_ROLE.to_be_bytes());
    b
}

/// Whether `prelude` asks to stop the core.
pub fn is_stop(prelude: &[u8; PRELUDE_LEN]) -> bool {
    prelude[..4] == MAGIC && prelude[6..] == STOP_ROLE.to_be_bytes()
}

fn mac(key: &Key, nonce: &[u8; NONCE_LEN]) -> Blake2sMac256 {
    let mut m = <Blake2sMac256 as KeyInit>::new_from_slice(key.as_bytes()).expect("32 bytes");
    m.update(CONTEXT);
    m.update(nonce);
    m
}

/// The proof of the core's random number: keyed BLAKE2s-256 over [`CONTEXT`] and the number.
pub fn proof(key: &Key, nonce: &[u8; NONCE_LEN]) -> [u8; PROOF_LEN] {
    mac(key, nonce).finalize().into_bytes().into()
}

/// Whether `proof` holds (compared in constant time).
pub fn holds(key: &Key, nonce: &[u8; NONCE_LEN], proof: &[u8; PROOF_LEN]) -> bool {
    mac(key, nonce).verify_slice(proof).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes are fixed for good: a later program must still stop this core.
    #[test]
    fn the_brake_is_fixed() {
        assert_eq!(stop_prelude(), *b"PXNT\x00\x00\xFF\xFF");
        assert!(is_stop(b"PXNT\x00\x07\xFF\xFF"));
        assert!(!is_stop(b"PXNT\x00\x01\x00\x01"));
        let key = Key::from_bytes([3; 32]);
        let p = proof(&key, &[7; NONCE_LEN]);
        let hex: String = p.iter().map(|b| format!("{b:02x}")).collect();
        // (keyed BLAKE2s-256, as Python's hashlib.blake2s computes it)
        assert_eq!(hex, "08feb276e6f87bd2f070e328ad949288130e1f0df1d6cf1fd1ba7d33ed144a93");
        assert!(holds(&key, &[7; NONCE_LEN], &p));
        assert!(!holds(&Key::from_bytes([4; 32]), &[7; NONCE_LEN], &p));
        assert!(!holds(&key, &[8; NONCE_LEN], &p));
    }
}
