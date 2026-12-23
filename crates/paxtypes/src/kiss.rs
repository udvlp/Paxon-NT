//! The checksum between the computer and a KISS TNC.

use serde::{Deserialize, Serialize};

/// The checksum of the data frames between the computer and a KISS TNC: a line that loses or
/// changes bytes then costs a frame, not a wrong one on the air or in the text. The TNC must
/// know it; its parameters go without one always.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KissChecksum {
    /// Plain KISS
    #[default]
    None,
    /// SMACK: CRC-16, announced by the highest bit of the type byte. The TNC sends its frames
    /// with it too once it has got one.
    Smack,
    /// The checksum of RMNC and FlexNet, announced by the type byte 0x20 (in plain KISS that is
    /// port 2, so only port 0 is used with it).
    Rmnc,
}

impl KissChecksum {
    /// All values in the order of the combo box.
    pub const ALL: [KissChecksum; 3] =
        [KissChecksum::None, KissChecksum::Smack, KissChecksum::Rmnc];

    /// The highest KISS port that can be used with it: its mark in the type byte takes a bit
    /// of the port.
    pub const fn max_port(self) -> u8 {
        match self {
            KissChecksum::None => 15,
            KissChecksum::Smack => 7,
            KissChecksum::Rmnc => 0,
        }
    }

    /// This checksum if the KISS port can be used with it, else none.
    pub fn for_port(self, port: u32) -> KissChecksum {
        if port <= u32::from(self.max_port()) { self } else { KissChecksum::None }
    }

    pub fn is_none(&self) -> bool {
        *self == KissChecksum::None
    }
}
