//! AX.25 layer 2: frames, the link state machine with timers T1, T2, T3, digipeating. No I/O
//! and no UI: the caller feeds frames and time and sends what it returns.
//!
//! The behaviour follows TheFirmware 2.7b: the same state tables, round trip measurement, poll
//! with an I frame, frame collector (for any number of gaps), own busy and digipeater. Modulo 8,
//! and modulo 128 of AX.25 2.2. See [`Engine`] for the deviations from TheFirmware.

mod engine;
mod frame;
mod params;
mod queue;

pub use engine::{
    Concern, ConnectError, Counts, Engine, Event, EventKind, LinkInfo, LinkSnapshot, Mark,
    NodeLinkSnapshot, Reason, State, format_frmr,
};
pub use frame::{
    Callsign, Control, Digi, Frame, FrameKind, MAX_DIGIS, MAX_INFO, PID_TEXT, Supervisory,
    Unnumbered, is_long_enough, normalize_legacy_ssid, parse_path, via_to_string,
};
pub use params::{AirTime, DEFAULT_PARAMS_TEXT, MAX_FRAME_EXT, Params, Version, Window};
pub use queue::{drop_outdated, is_ui};
