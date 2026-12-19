//! The protocol of binary files.

use serde::{Deserialize, Serialize};

/// The protocol the other station of a connection uses for files: set by `//binmode`, or
/// DIDADIT when its SID offers it; the send dialog starts with it. Not known yet: `None` where
/// it is kept (`Option<BinaryProtocol>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BinaryProtocol {
    Text,
    AutoBin,
    Didadit,
}

impl BinaryProtocol {
    /// The number the earlier Paxon stored as `BinMode` of a saved connection (0: unknown).
    pub fn number(self) -> u8 {
        match self {
            BinaryProtocol::Text => 1,
            BinaryProtocol::AutoBin => 2,
            BinaryProtocol::Didadit => 5,
        }
    }

    /// The protocol of a stored number; `None` for unknown (0) and for numbers it does not
    /// know.
    pub fn from_number(n: i64) -> Option<BinaryProtocol> {
        match n {
            1 => Some(BinaryProtocol::Text),
            2 => Some(BinaryProtocol::AutoBin),
            5 => Some(BinaryProtocol::Didadit),
            _ => None,
        }
    }
}
