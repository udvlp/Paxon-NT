//! The other station: its kind and what happens when it connects.

use serde::{Deserialize, Serialize};

/// Kind of the other station of a connection. In the station database `Unknown` is
/// "Automatisch": the type then comes from the connect text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StationType {
    #[default]
    Unknown,
    Digi,
    Box,
    Convers,
    Terminal,
    Cluster,
}

impl StationType {
    /// All types in the order of their numbers (and of the combo box of the station dialog).
    pub const ALL: [StationType; 6] = [
        StationType::Unknown,
        StationType::Digi,
        StationType::Box,
        StationType::Convers,
        StationType::Terminal,
        StationType::Cluster,
    ];

    /// The number the earlier Paxon stored (settings, station database): 1 (unknown) to 6
    /// (cluster).
    pub fn number(self) -> u8 {
        self as u8 + 1
    }

    /// The type of a stored number. Older versions also stored the bounds 0 and 7: everything
    /// outside the real types counts as `Unknown`.
    pub fn from_number(n: i64) -> StationType {
        match n {
            2 => StationType::Digi,
            3 => StationType::Box,
            4 => StationType::Convers,
            5 => StationType::Terminal,
            6 => StationType::Cluster,
            _ => StationType::Unknown,
        }
    }

    /// `Some` only for a set type; `Unknown` leaves the detected type alone.
    pub fn known(self) -> Option<StationType> {
        (self != StationType::Unknown).then_some(self)
    }
}

/// What happens to an incoming connect. A station of the database may have its own
/// (`Option<IncomingConnect>`, `None`: the global setting applies).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IncomingConnect {
    /// On the next free channel; without one the other station gets a message and is
    /// disconnected.
    #[default]
    Accept,
    /// No answer at all.
    Ignore,
    /// Answered with DM (busy).
    Busy,
}

impl IncomingConnect {
    /// All values in the order of their numbers (and of the combo boxes).
    pub const ALL: [IncomingConnect; 3] =
        [IncomingConnect::Accept, IncomingConnect::Ignore, IncomingConnect::Busy];

    /// The number the earlier Paxon stored: 1 (accept) to 3 (busy).
    pub fn number(self) -> u8 {
        self as u8 + 1
    }

    /// The value of a stored number; `None` outside 1 to 3.
    pub fn from_number(n: i64) -> Option<IncomingConnect> {
        match n {
            1 => Some(IncomingConnect::Accept),
            2 => Some(IncomingConnect::Ignore),
            3 => Some(IncomingConnect::Busy),
            _ => None,
        }
    }
}
