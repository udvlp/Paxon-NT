//! The events that can sound.

use serde::{Deserialize, Serialize};

/// An event with a sound: number of its settings key (`Sounds\NN` of the earlier Paxon, the
/// key in the station database) and name in the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundEvent {
    Connecting,
    ConnectedOut,
    ConnectedIn,
    Disconnecting,
    Disconnected,
    LinkFailure,
    Ring,
    RxActive,
    RxInactive,
    Tx,
    TransferStart,
    TransferSuccess,
    TransferCancel,
    TransferError,
    PgpValid,
    PgpUnknown,
    PgpWrong,
    ChannelSwitch,
    ProgramStart,
    ProgramEnd,
}

/// Properties of an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundEventInfo {
    /// Number of the settings key (`Sounds\NN`).
    pub id: u8,
    /// Name in the settings file (`[sounds.<name>]`).
    pub name: &'static str,
    pub announcement_possible: bool,
    /// No setting per station.
    pub only_global: bool,
    /// Frequent event: dropped while another sound plays (unless that one has low priority and
    /// this one has not).
    pub parallel: bool,
    pub low_priority: bool,
}

const fn info(
    id: u8,
    name: &'static str,
    announcement_possible: bool,
    only_global: bool,
    parallel: bool,
    low_priority: bool,
) -> SoundEventInfo {
    SoundEventInfo { id, name, announcement_possible, only_global, parallel, low_priority }
}

impl SoundEvent {
    /// All events in the order of their numbers.
    pub const ALL: [SoundEvent; 20] = [
        SoundEvent::Connecting,
        SoundEvent::ConnectedOut,
        SoundEvent::ConnectedIn,
        SoundEvent::Disconnecting,
        SoundEvent::Disconnected,
        SoundEvent::LinkFailure,
        SoundEvent::Ring,
        SoundEvent::RxActive,
        SoundEvent::RxInactive,
        SoundEvent::Tx,
        SoundEvent::TransferStart,
        SoundEvent::TransferSuccess,
        SoundEvent::TransferCancel,
        SoundEvent::TransferError,
        SoundEvent::PgpValid,
        SoundEvent::PgpUnknown,
        SoundEvent::PgpWrong,
        SoundEvent::ChannelSwitch,
        SoundEvent::ProgramStart,
        SoundEvent::ProgramEnd,
    ];

    pub fn info(self) -> SoundEventInfo {
        use SoundEvent::*;
        match self {
            Connecting => info(0, "connecting", true, false, false, true),
            ConnectedOut => info(1, "connected_out", true, false, false, false),
            ConnectedIn => info(2, "connected_in", true, false, false, false),
            Disconnecting => info(3, "disconnecting", true, false, false, true),
            Disconnected => info(4, "disconnected", true, false, false, false),
            LinkFailure => info(5, "link_failure", true, false, false, false),
            Ring => info(6, "ring", true, false, true, false),
            RxActive => info(7, "rx_active", false, false, true, true),
            RxInactive => info(8, "rx_inactive", false, false, true, true),
            Tx => info(9, "tx", false, false, true, true),
            TransferStart => info(10, "transfer_start", false, false, false, false),
            TransferSuccess => info(11, "transfer_success", false, false, false, false),
            TransferCancel => info(12, "transfer_cancel", false, false, false, false),
            TransferError => info(13, "transfer_error", false, false, false, false),
            PgpValid => info(14, "pgp_valid", false, true, false, false),
            PgpUnknown => info(15, "pgp_unknown", false, true, false, false),
            PgpWrong => info(16, "pgp_wrong", false, true, false, false),
            ChannelSwitch => info(17, "channel_switch", false, true, true, true),
            ProgramStart => info(18, "program_start", false, true, false, false),
            ProgramEnd => info(19, "program_end", false, true, false, false),
        }
    }

    /// Number of the settings key (`Sounds\NN`, the key in the station database).
    pub fn id(self) -> u8 {
        self.info().id
    }

    /// Name in the settings file, the same as in serialized form.
    pub fn name(self) -> &'static str {
        self.info().name
    }

    pub fn from_id(id: u8) -> Option<SoundEvent> {
        Self::ALL.get(usize::from(id)).copied()
    }

    pub fn from_name(name: &str) -> Option<SoundEvent> {
        Self::ALL.into_iter().find(|e| e.name() == name)
    }
}

/// The default sound scheme, which Paxon sets up when there are no sound settings: event and
/// WAV file in `Sound\Default`.
pub const DEFAULT_SOUNDS: [(SoundEvent, &str); 10] = [
    (SoundEvent::ConnectedOut, "Paxon Connected (outgoing).wav"),
    (SoundEvent::ConnectedIn, "Paxon Connected (incoming).wav"),
    (SoundEvent::Disconnected, "Paxon Disconnected.wav"),
    (SoundEvent::LinkFailure, "Paxon Disconnected.wav"),
    (SoundEvent::Ring, "Paxon Ring.wav"),
    (SoundEvent::RxActive, "Paxon Line Received (active).wav"),
    (SoundEvent::RxInactive, "Paxon Line Received (inactive).wav"),
    (SoundEvent::TransferSuccess, "Paxon File Transfer Complete.wav"),
    (SoundEvent::PgpValid, "Paxon PGP Signature Valid.wav"),
    (SoundEvent::ChannelSwitch, "Paxon Channel Switch.wav"),
];

/// What sounds for an event; undefined: the default of the event (for a station: the global
/// setting). The order is that of the stored numbers.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    #[default]
    Undefined,
    Silence,
    PcSpeaker,
    Wave,
}

impl Signal {
    /// The number the earlier Paxon stored (and the station database stores): 0 to 3.
    pub fn number(self) -> u8 {
        self as u8
    }

    /// The signal of a stored number; out of range means `Undefined`.
    pub fn from_number(n: i64) -> Signal {
        match n {
            1 => Signal::Silence,
            2 => Signal::PcSpeaker,
            3 => Signal::Wave,
            _ => Signal::Undefined,
        }
    }
}

/// The announcement of an event: voice or Morse code of the call (stored, but not played by
/// Paxon); undefined: the default. The order is that of the stored numbers.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Announcement {
    #[default]
    Undefined,
    Silence,
    Voice,
    Cw,
}

impl Announcement {
    /// The number the earlier Paxon stored (and the station database stores): 0 to 3.
    pub fn number(self) -> u8 {
        self as u8
    }

    /// The announcement of a stored number; out of range means `Undefined`.
    pub fn from_number(n: i64) -> Announcement {
        match n {
            1 => Announcement::Silence,
            2 => Announcement::Voice,
            3 => Announcement::Cw,
            _ => Announcement::Undefined,
        }
    }
}
