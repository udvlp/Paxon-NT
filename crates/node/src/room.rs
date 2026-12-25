//! A room in the state kept across a restart, a number of frames, without a limit `usize::MAX`:
//! written the same by programs of 32 and of 64 bits, each reads what the other one has kept.

use serde::{Deserialize, Deserializer, Serializer};

pub fn serialize<S: Serializer>(room: &usize, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_u64(if *room == usize::MAX { u64::MAX } else { *room as u64 })
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
    u64::deserialize(d).map(|n| usize::try_from(n).unwrap_or(usize::MAX))
}
