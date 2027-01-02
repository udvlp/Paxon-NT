//! The link engine: state tables, timers, sending and receiving, host side.

use std::collections::VecDeque;
use std::fmt;
use std::num::NonZeroU32;

use crate::frame::{
    CTL_PF, CTL_XID, Callsign, Control, Digi, Frame, FrameKind, MAX_DIGIS, MAX_INFO, PID_SEGMENT,
    PID_TEXT, Supervisory, Unnumbered, parse_path, reverse_path, same_path, via_to_string,
};
use crate::params::{AirTime, Params, Version, Window};

mod host;
mod link;
mod master;
mod persist;
mod rx;
mod short;
mod tables;

pub use persist::{LinkSnapshot, NodeLinkSnapshot};

use link::{Flags, Info, LastI, Link, NextI, Phase, Timer};
use master::{Master, Polled};
use short::Short;
use tables::*;

/// Link states, numbered as in TheFirmware.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum State {
    Disconnected = 0,
    LinkSetup,
    FrameReject,
    DisconnectRequest,
    InfoTransfer,
    RejSent,
    WaitAck,
    DeviceBusy,
    RemoteBusy,
    BothBusy,
    WaitAckDeviceBusy,
    WaitAckRemoteBusy,
    WaitAckBothBusy,
    RejSentDeviceBusy,
    RejSentRemoteBusy,
    RejSentBothBusy,
}

impl State {
    /// The state with TheFirmware's number `n` (0 to 15).
    const fn from_number(n: u8) -> State {
        match n {
            0 => State::Disconnected,
            1 => State::LinkSetup,
            2 => State::FrameReject,
            3 => State::DisconnectRequest,
            4 => State::InfoTransfer,
            5 => State::RejSent,
            6 => State::WaitAck,
            7 => State::DeviceBusy,
            8 => State::RemoteBusy,
            9 => State::BothBusy,
            10 => State::WaitAckDeviceBusy,
            11 => State::WaitAckRemoteBusy,
            12 => State::WaitAckBothBusy,
            13 => State::RejSentDeviceBusy,
            14 => State::RejSentRemoteBusy,
            15 => State::RejSentBothBusy,
            _ => panic!("no state of TheFirmware"),
        }
    }
}

/// Why a link ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// DISCONNECTED fm
    Normal,
    /// BUSY fm: DM or DISC during link setup, connect collision on another path
    Busy,
    /// LINK FAILURE: no answer after N2 tries
    LinkFailure,
}

/// A place in the row of frames sent ([`Engine::mark`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    frame: u64,
    /// When it is off the air, as reckoned.
    at: u64,
}

/// What an event reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// CONNECTED to: an outgoing link (or one set up again) is up.
    Connected,
    /// A SABM waits for [`Engine::accept`] or [`Engine::refuse`].
    Incoming,
    Disconnected(Reason),
    /// LINK RESET fm (remote) or to.
    LinkReset {
        remote: bool,
    },
    /// FRAME REJECT fm (remote) or to, with the three FRMR bytes.
    FrameReject {
        remote: bool,
        frmr: [u8; 3],
    },
    /// CONNECT REQUEST fm: a SABM refused without asking (no free link, V1, other own call);
    /// `path` holds the calling station.
    ConnectRequest,
    /// Received data.
    Data(Vec<u8>),
    /// A SABM for the node ([`Engine::set_node_calls`]) waits for [`Engine::accept`] or
    /// [`Engine::refuse`]: to one of its calls, or from `peer` to another station (`my`) with
    /// the node as the digipeater whose turn it is; or for a guest
    /// ([`Engine::set_guest_calls`]). `via` is the path back to `peer`, the
    /// digipeaters the answer starts behind marked as repeated: up to the last mark it is, read
    /// backwards, the node's call and the rest of the way to `my`.
    NodeIncoming {
        my: Callsign,
        peer: Callsign,
        via: Vec<Digi>,
    },
    /// The information field of a received I frame on a link of the node.
    NodeData {
        pid: u8,
        data: Vec<u8>,
    },
    /// A frame the node is to repeat, on whatever port it chooses: as received, but marked as
    /// repeated by the node ([`Engine::send_frame`]).
    NodeDigipeat(Vec<u8>),
    /// Whether the other station takes a SABME (AX.25 2.2), as a link being set up has shown: it
    /// has answered ours or sent its own; or it has answered only the SABM that followed. A
    /// station that does not answer at all tells nothing ([`Engine::set_old_stations`]).
    TakesSabme(bool),
    /// A received or sent frame (only with [`Engine::set_monitoring`]).
    Monitor {
        frame: Frame,
        sent: bool,
    },
}

/// An event for the host. `handle`, `my_call` and `path` are those of the link (0 and empty
/// without one); `path` is the other station and the digipeaters towards it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub handle: u32,
    pub my_call: String,
    pub path: String,
    pub kind: EventKind,
}

/// "87 00 01": the FRMR bytes as Paxon prints them.
pub fn format_frmr(b: &[u8; 3]) -> String {
    format!("{:02X} {:02X} {:02X}", b[0], b[1], b[2])
}

/// State of a link for the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkInfo {
    pub state: State,
    pub tries: u32,
    /// I frames not yet acknowledged or not yet sent.
    pub unack: usize,
    /// Current T1 value in ms.
    pub t1: u32,
    pub max_frame: u32,
    /// The longest I field the other station takes (XID).
    pub max_info: usize,
    /// The other station is a DAMA master; the link sends only when polled.
    pub dama: bool,
    /// The smoothed round trip time in ms.
    pub srtt: u32,
    /// I frames sent since the link was made, the repeated ones included.
    pub i_sent: u32,
    /// I frames sent again (after T1, REJ or SREJ).
    pub i_resent: u32,
    /// I frames received in sequence.
    pub i_received: u32,
    /// REJ and SREJ frames received.
    pub rejects: u32,
}

/// What a received frame means to an engine ([`Engine::concern`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Concern {
    /// It only monitors it.
    Nothing,
    /// It has no link for it but answers it, passes it on or takes a connect.
    Answers,
    /// It belongs to one of its links.
    Link,
}

/// What the links of a port have carried ([`Engine::take_counts`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Counts {
    /// I frames sent, the repeated ones included.
    pub i_sent: u64,
    /// I frames sent again.
    pub i_resent: u64,
    /// I frames received in sequence.
    pub i_received: u64,
    /// I frames received again that had been taken: the acknowledgement was lost or late.
    pub i_repeated: u64,
    /// Links that were up and ended without an answer.
    pub failures: u64,
}

impl Counts {
    pub fn add(&mut self, other: Counts) {
        self.i_sent += other.i_sent;
        self.i_resent += other.i_resent;
        self.i_received += other.i_received;
        self.i_repeated += other.i_repeated;
        self.failures += other.failures;
    }
}

/// Why [`Engine::connect`] failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectError {
    /// A link between the two calls exists.
    Exists,
    /// Invalid call or path, or own call = destination.
    BadCall,
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ConnectError::Exists => "link exists",
            ConnectError::BadCall => "invalid call",
        })
    }
}

impl std::error::Error for ConnectError {}

const A3: u32 = 2; // T1 = A3 x SRTT
const RTT_MIN: u32 = 100;
const RTT_MAX: u32 = 40950;
/// T1 at most while a link waits past N2 for the shortest outage (@L).
const T1_HOLD_MAX: u32 = 30_000;
/// Air time samples kept.
const AIR_SAMPLES: usize = 8;
/// Two I frames further apart (ms) did not come in one burst.
const AIR_GAP_MAX: u64 = 10_000;
/// Slower than this (µs per byte, about 270 bit/s) is no burst either.
const AIR_US_MAX: u32 = 30_000;
/// Faster than this (µs per byte, 1 Mbit/s) the two frames were handed over together (a
/// batch read from the device at one time), not received one after the other.
const AIR_US_MIN: u64 = 8;
/// Bytes on the air besides the frame: FCS, flag, bit stuffing.
const HDLC_EXTRA: usize = 4;
/// T2 at most from the air time.
const T2_AUTO_MAX: u32 = 5000;
/// T2 of a channel of unknown speed until it has been measured: a frame of 256 bytes at
/// 1200 bit/s.
const T2_LEARN_START: u32 = 2200;
/// T2 from the air time is so many times as long for a station that ends its bursts with a
/// poll: a frame lost in the burst does not let it expire.
const T2_POLLS: u32 = 2;
/// Polls with I frames at the end of a burst from which on a station counts as such a one, and
/// how many are counted at most ([`Link::polls`]).
const POLLS_ENOUGH: u8 = 2;
const POLLS_MAX: u8 = 3;
/// µs per byte of a radio channel whose speed has not been measured yet: 1200 bit/s.
const US_UNKNOWN: u64 = 6667;
/// What has been handed to the device adds at most this much to T1 (ms).
const SEND_LEFT_MAX: u32 = 60_000;
/// T1 rests at most this long in one go while the device waits for the channel (ms): a DCD that
/// hangs must not keep a link for ever.
const WAIT_MAX: u32 = 20_000;
/// DAMA slave: T1, T2 and T3 rest; when nothing has been heard from the master for this long
/// the link works without DAMA again, T1 expiring at once.
const DAMA_T1: u32 = 180_000;
/// DAMA slave: the port stays held this long after the last frame of a slave link (FlexNet:
/// 10 ticks of the channel and 1000 ms transmit hold).
const DAMA_HOLD: u64 = 2000;
/// DAMA, digipeater on a held port: a station the master has polled through us may answer
/// it at once for this long after the repeated poll can have gone out, and after each frame
/// of its answer (ms).
const DAMA_DIGI_ANSWER: u64 = 3000;
/// Received I frames a link keeps for a host that takes nothing; further ones are not taken
/// (and answered with RNR).
const RCVD_MAX: usize = 64;
/// The time until a station that is not ready to receive is polled, the first one at least and
/// the longest.
const BUSY_POLL: u32 = 10_000;
const BUSY_POLL_MAX: u32 = 60_000;

/// Everything of the engine but the link table, so that a link and the rest can be borrowed
/// at the same time.
struct Core {
    params: Params,
    own: Vec<Callsign>,
    /// The calls of the node.
    node: Vec<Callsign>,
    /// The calls of other programs ([`Engine::set_guest_calls`]).
    guests: Vec<Callsign>,
    next_handle: u32,
    monitoring: bool,
    outbox: Vec<Vec<u8>>,
    events: Vec<Event>,
    /// The frame being processed, valid while `in_rx`.
    rx: Frame,
    /// The first byte of its control field as received (FRMR repeats it).
    rx_ctl: u8,
    in_rx: bool,
    /// Links in the table when the frame came in, those of the node not counted.
    active_links: usize,
    /// Length of the frame being processed (without FCS).
    rx_len: usize,
    /// ms passed (sum of `advance`).
    now: u64,
    /// Frames put into the outbox so far.
    sent: u64,
    /// Air time of the channel: the last samples in µs per byte, from I frames of a burst.
    air: [u32; AIR_SAMPLES],
    air_n: usize,
    /// DAMA: the port is held until then (ms); a slave link keeps moving it on.
    dama_until: u64,
    /// On a radio channel: when what has been handed to the device can have gone out (ms).
    on_air_until: u64,
    /// The same from the measured or known speed only (none while it is unknown): the round
    /// trip measurement leaves out no more than this, so that the upper bound of `own_air`,
    /// itself a whole round trip, does not take the measurement down to nothing.
    on_air_low: u64,
    /// µs per byte at most, from own bursts acknowledged whole (0: none yet).
    own_air: u32,
    /// DAMA: a master has polled a slave link; frames may go out until they are taken from
    /// the outbox (a connect accepted later still answers the SABM; a poll that brought no
    /// frame ends with the outbox taken empty).
    released: bool,
    /// Frames without a link (UI, answers, digipeated) held while the port is held.
    held: Vec<Held>,
    /// The port polls its users.
    master: Option<Master>,
    /// Header compression: the neighbours it is agreed with; None: never set.
    compression: Option<Vec<Callsign>>,
    /// The number of the link in the SABM or UA being processed (0: none), and one we can
    /// give the link.
    rx_number: u16,
    free_number: u16,
    /// DAMA, digipeater on a held port: the station the master has polled through us, the
    /// master, and until when (ms) the station's frames to the master are repeated at once.
    digi_answer: Option<(Callsign, Callsign, u64)>,
    /// The device waits for a free channel with frames handed over ([`Engine::set_waiting`]).
    waiting: bool,
    /// How long the timers have rested for that in one go (ms).
    waited: u32,
    /// How many of the frames sent have gone out, as the device tells
    /// ([`Engine::frames_out`]); None: it does not tell.
    gone: Option<u64>,
    /// The paths to stations that take no SABME ([`Engine::set_old_stations`]).
    old_stations: Vec<String>,
    /// Since they were taken last.
    counts: Counts,
}

/// A frame held while the port is held.
enum Held {
    /// Our own, with the number for a short header ([`Core::short_number`]).
    Own(Frame, Option<u16>),
    /// Another station's as it goes out, or one the host has built.
    Raw(Vec<u8>, Frame),
}

/// AX.25 layer 2 of one port: all links of the own calls on it, and the digipeater.
///
/// The engine is pure logic. It neither reads the clock nor sends itself: [`advance`] (or
/// [`tick`]) passes the time, [`input`] a received frame (without FCS), and the frames to send
/// and the events for the host wait in [`take_outbox`] and [`take_events`]. Call [`process`]
/// after input and host requests: it sends I frames, passes received data to the host and
/// handles own busy.
///
/// Deviations from TheFirmware:
/// * An incoming SABM is not answered at once: [`EventKind::Incoming`] asks the host, which
///   answers with [`accept`] or [`refuse`].
///   A DISC before the host has answered gets a DM and ends the link for the host.
/// * Incoming links start with T1 = 2 x F instead of the last outgoing value.
/// * A DISC without answer after N2 tries ends the link as asked (DISCONNECTED), without one
///   more DISC (AX.25 2.2; TheFirmware reports LINK FAILURE).
/// * A burst acknowledged only after T1 has expired, and not by the final of the poll (which
///   follows a lost acknowledgement as well), gives no round trip sample, but SRTT grows by a
///   quarter: T1 follows a round trip longer than 2 x SRTT.
/// * An FRMR repeated after T1 goes to the station of the link as a response.
/// * AX.25 2.2 (TheFirmware knows 2.0 only), chosen per link by `@V`
///   ([`Version`](crate::Version)): a SABME sets up a link with modulo 128 (`@K` frames per
///   burst), an XID command is answered with the own parameters (half duplex, implicit reject,
///   I fields of 256 octets) and the other station's window, I field length and N2 apply, a
///   SREJ sends the one frame again, segments (PID 0x08) are put together. On a modulo 128 link
///   an error sets the link up again with SABME instead of an FRMR. Own connects with
///   `@V 2` send SABME and fall back to SABM after an FRMR, a DM, a DISC or two SABME without
///   answer (links of the node through another node send SABM at once, FlexNet drops a SABME
///   to another station; so do those to stations known to take none,
///   [`set_old_stations`](Engine::set_old_stations)). When a SABM and a SABME cross, the link
///   gets modulo 8 on both sides: the station with the SABM leaves the SABME without answer;
///   after the UA of a SABME the XID with the own parameters follows. A modulo 8 link behaves
///   as with 2.0. Not done: SREJ sent (the XID asks for REJ; the frame collector keeps what
///   comes out of sequence), segmenting own data (the host's data is a stream of I frames),
///   T1 from XID (T1 follows the round trip). With `@V 0` a SABME to an own call is answered
///   with FRMR, so that AX.25 2.2 stations fall back to SABM.
/// * An I frame with a too long information field gets an FRMR with Y set ($04).
/// * A SABM in information transfer is a link reset also when the other station has sent only
///   S frames on the link.
/// * A DISC in the disconnected state is always answered with DM (final = its poll).
/// * The frame collector keeps I frames out of sequence with any number of gaps (TheFirmware:
///   after one lost frame). An old frame sent again that looks new by its number is recognised
///   by what was taken with its N(S) before, as FlexNet does.
/// * After T1 a short I frame polls only if it is the only one outstanding, else an RR does
///   (TheFirmware: the oldest I frame): LinBPQ keeps an older frame than the last one as one
///   out of sequence and takes it for a new one when its number comes round.
/// * An old I frame sent again (our acknowledgement was lost) gets an RR (with final if it
///   polls; after T2 otherwise, unless a REJ or RNR waits already), not a REJ: a REJ would
///   have the other station repeat the frames sent since as well (TheFirmware answers with
///   REJ). A frame after a gap still gets the REJ.
/// * In information transfer a link fails after N2 tries only when the other station has not
///   answered for `@L` (default 90 s, as FlexNet); past N2, T1 grows by 1/8 per poll up to
///   30 s. `@L 0` fails after N2 tries as TheFirmware.
/// * On a radio channel ([`AirTime`](crate::AirTime)) T2 is at least the air time of the next
///   frame of a burst (as long as the longer of the last two, 1.25 x + 50 ms, at most 5 s),
///   so that the acknowledgement does not follow every frame (FlexNet: one frame time at the
///   channel's baud rate). An unknown speed is measured from I frames of a burst with nothing
///   sent in between; until then T2 is 2.2 s. It is twice as long for a station that ends its
///   bursts with a poll (LinBPQ), whose final acknowledges them: the RR of a T2 that expires
///   where a frame of the burst is lost goes out together with the final, and LinBPQ then sends
///   the next burst twice.
/// * On a radio channel T1 and the round trip measurement start once what has been handed to
///   the device can have gone out, estimated from the air time of its bytes (TheFirmware
///   starts T1 when layer 1 has sent the frame, FlexNet stops T1 while its transmitter is
///   keyed; a KISS TNC reports neither). An unknown speed counts as 1200 bit/s until it has
///   been measured from received bursts or bounded by own bursts acknowledged whole; the
///   round trip measurement leaves out only the air time at a known or measured speed. Two
///   frames handed over at one time give no air time sample.
/// * While a device that waits for a free channel itself holds frames
///   ([`set_waiting`](Engine::set_waiting)), T1 and the round trip measurement rest, for at
///   most 20 s in one go: otherwise the engine repeats what has not been sent yet (SABMs
///   that then reset the link, polls).
/// * A device that tells when each frame has gone out ([`frames_out`](Engine::frames_out), KISS
///   with ACKMODE) starts T1 and the round trip measurement of a link then, as TheFirmware
///   does. Until it does, T1 rests once the estimate has run out, for at most 20 s.
/// * DAMA slave as FlexNet does it (TheFirmware 2.7b differs in details): a link whose other
///   station marks its frames as a DAMA master (bit 0x20 of the source SSID byte clear) is a
///   slave link while that holds. The port then sends nothing until the master's command with
///   poll on a slave link releases one transmission: the answer with final, then the I frames
///   without poll and whatever else waits (other links, UI, digipeated frames); the port stays
///   held 2 s after the last slave link. A slave link never polls (DISC, and SABM while the
///   port is held, go without poll), acknowledges only in the answer to the poll (no T2), has
///   no T3 and no round trip measurement, and takes the master's poll (an S or I frame) as the
///   final of a poll of its own: what the poll does not acknowledge is sent again (all of it,
///   where FlexNet sends one frame per poll). Its DISC goes out with the next poll (instead of
///   a DM) and is repeated by T1, as the master polls no link it has cleared. After 3 minutes
///   without a frame of the master the link works without DAMA again, T1 expiring at once. A
///   poll, SABM, DISC or FRMR of any link held while the port is held starts T1 when it goes
///   out. [`dama`](Engine::dama) tells the host while the port is held: the devices then send
///   as soon as the channel is free (KISS: persistence 255 and slot time 0, as early versions
///   of TheFirmware's DAMA did); FlexNet even ignores the DCD. As digipeater on a held port
///   the frames of a master go out at once (TheFirmware 2.7b holds them as well), and a
///   station the master has polled through us answers it at once (3 s after the repeated
///   poll and after each frame of the answer); its other frames wait for the release.
/// * DAMA master ([`set_dama_master`](Engine::set_dama_master); TheFirmware knows the slave
///   only), after the rule of (X)NET: the port polls the links on it one after the other, the
///   next one once the final has come or the time for the answer is over (the longest frame
///   and twice the TXDELAY, taken as 300 ms; each frame heard starts it again). The rest of
///   the answer after the final is left to the device, which waits for a free channel; only
///   the same user is not polled again before the time of the longest frame has passed since
///   its last one, as the poll acknowledges what has come. A user
///   is polled when more turns have passed it by than its priority says: 5 for a new one, 2
///   after an I frame of it, one more after 11 polls without (at most 16), half of it with
///   frames waiting for it. From 9 on, and after 3 polls without an answer, it is polled every
///   10 s only. The poll is the last I frame of the window; an RR, RNR or REJ if there is none,
///   when it has more to say, and after a poll without an answer (an I frame up to 30 bytes
///   may poll again). The window is maxframe; only with [`Window::Grow`](crate::Window::Grow) or
///   [`Window::Adapt`](crate::Window::Adapt), which the program does not set, it grows by one
///   after I frames acknowledged whole and is halved when they are not twice in a row. T1, T2
///   and T3 rest, no round trip is measured: a poll without an answer counts as T1 expired, N2
///   and `@L` apply. Every 30 s a pause of 1 s takes new connects. Whatever else goes out (UA to
///   a connect, DM, UI, repeated frames) waits until the user polled has answered, the answer to
///   a user's own poll until its turn, which comes at once. All own frames carry the DAMA bit.
///   When it ends the links poll one after the other, so that the slaves learn it. Not done:
///   I frames to other users during the wait on a full duplex port (the engine does not know of
///   one).
/// * Header compression of FlexNet ([`set_compression`](Engine::set_compression)) on links the
///   node carries on over a neighbour, modulo 8 only: SABM and UA have the number of the link
///   (1 to 1000) in two bytes, I, S, DISC and FRMR frames then the short header; SABM, UA and
///   DM always the full one. A UA has a number only if the SABM had one. A SABM not answered
///   twice goes without the number every other time, and at once after an FRMR. After 3 polls
///   without an answer the headers are full until the other station answers one; when that has
///   happened 3 times without a short one from it, until a short one comes. Full headers are
///   taken at any time.
/// * While data waits for a station that is not ready to receive (RNR) and nothing is
///   outstanding, it is polled after T1, 10 s at least, then after twice the time each, 60 s at
///   most (AX.25 2.2, 6.4.9 polls after T1; TheFirmware waits for T3, for ever without one): the
///   RR that tells of its end may be lost, and not every station repeats it. Not under DAMA.
/// * In own busy at most 64 received I frames are kept; further ones are not acknowledged and
///   answered with RNR.
/// * Own busy is announced with an RNR after T2 also when no acknowledgement is due, and a REJ
///   or RNR waiting for T2 goes out before I frames instead of being replaced by their N(R)
///   (AX.25 2.2, 6.4.4.1 and 6.4.10); a poll with RR while a REJ waits is a REJ command with
///   poll.
/// * When own busy ends while a poll is outstanding, an RR response clears it instead of a
///   second poll (AX.25 2.2, 4.2.1). The RR poll when own busy ends otherwise waits for its
///   final before I frames go out.
/// * A response with final has everything outstanding sent again only while a poll waits for it
///   (or as a SREJ): when two polls have waited for the channel, the second final sends nothing
///   again (TheFirmware sends the whole burst again, FlexNet one frame).
/// * [`send_data`](Engine::send_data) refuses data once the DISC has been sent.
/// * A link reset drops the data waiting to be sent only when I frames are outstanding; with all
///   acknowledged it goes out on the link set up again (AX.25 2.2; TheFirmware keeps it always).
/// * A disconnect requested after the data ([`disconnect`](Engine::disconnect) without `now`)
///   survives a link reset: the DISC follows the data that remains (TheFirmware and Paxon
///   forget the request and keep the link).
/// * A SABM while the own DISC waits for its answer gets a DM and ends the link (AX.25 2.2,
///   6.3.6.2; TheFirmware answers with UA).
/// * After a SABM with poll a DM without final does not refuse the connect (AX.25 2.2,
///   6.3.6.3).
/// * A TEST command is answered with a TEST response in any state (AX.25 2.2). With `@V 0` an
///   XID command on a link gets an FRMR as from a station before AX.25 2.2, but the link stays
///   in information transfer; without a link an XID with poll gets a DM.
/// * Links of a node ([`set_node_calls`](Engine::set_node_calls); without such calls nothing of
///   this applies): a connect to a call of the node, or through it as the digipeater whose turn
///   it is, is reported as [`EventKind::NodeIncoming`], whatever `Y` allows; what else the node
///   is to repeat as [`EventKind::NodeDigipeat`]. [`connect_as`](Engine::connect_as) sets up
///   links under calls that are not our own, their frames starting anywhere in the path. These
///   links give the host the I frames of every PID ([`EventKind::NodeData`]) and take them
///   ([`send_info`](Engine::send_info)). They are told from a link of the program with the same
///   two calls by the digipeater the node stands for.
/// * Guests ([`set_guest_calls`](Engine::set_guest_calls)): connects to their calls come as
///   [`EventKind::NodeIncoming`] too, and their links are like those of a node; nothing is
///   repeated for them.
/// * Frames with an invalid call in an address field (other characters than `A`-`Z` and
///   `0`-`9`, blanks inside, lower case) are only monitored: no link, no digipeating, no
///   answer.
///
/// [`advance`]: Engine::advance
/// [`tick`]: Engine::tick
/// [`input`]: Engine::input
/// [`take_outbox`]: Engine::take_outbox
/// [`take_events`]: Engine::take_events
/// [`process`]: Engine::process
/// [`accept`]: Engine::accept
/// [`refuse`]: Engine::refuse
pub struct Engine {
    links: Vec<Link>,
    core: Core,
    last_tick: Option<u64>,
}

impl Default for Engine {
    fn default() -> Self {
        Engine::new()
    }
}

// ---------------------------------------------------------------------------------------------
// Sending, timers, state machine (methods on the core with the link passed in)

impl Core {
    fn new_event(&mut self, kind: EventKind, l: Option<&Link>) {
        let (handle, my_call, path) = match l {
            Some(l) => (l.handle, l.my.to_string(), l.path()),
            None => (0, String::new(), String::new()),
        };
        self.events.push(Event { handle, my_call, path, kind });
    }

    fn event_reason(&mut self, l: &Link, reason: Reason) {
        self.new_event(EventKind::Disconnected(reason), Some(l));
    }

    fn event_monitor(&mut self, frame: Frame, sent: bool) {
        self.new_event(EventKind::Monitor { frame, sent }, None);
    }

    /// Connects to this call are not the program's: a call of the node, or of a guest.
    fn is_for_host(&self, a: &Callsign) -> bool {
        self.node.contains(a) || self.guests.contains(a) && !self.is_own(a)
    }

    fn is_own(&self, a: &Callsign) -> bool {
        self.own.contains(a)
    }

    fn init_link(&self, l: &mut Link) {
        l.irtt = self.params.irtt;
        l.n2 = self.params.n2;
        l.it1 = A3 * l.irtt;
        self.start_window(l);
        self.res_lnk(l);
    }

    /// The most I frames outstanding: maxframe (on a modulo 128 link @K), no more than the
    /// other station takes (XID).
    fn k_max(&self, l: &Link) -> u32 {
        let max = if l.ext { self.params.max_frame_ext } else { self.params.max_frame };
        max.min(l.peer_k).max(1)
    }

    fn start_window(&self, l: &mut Link) {
        let max = self.k_max(l);
        l.k = match self.params.window {
            Window::Fixed => max,
            _ => max.min(2),
        };
    }

    /// The link speaks AX.25 2.2 with modulo 128 (`ext`) or modulo 8: the window starts again.
    /// The caller sets the sequence numbers to 0 (`res_lnk`).
    fn set_modulo(&self, l: &mut Link, ext: bool) {
        if l.ext != ext {
            l.ext = ext;
            l.peer_k = 127;
            l.peer_n1 = MAX_INFO;
            self.start_window(l);
            l.clear_collector();
        }
    }

    /// Sends a frame built by `link_frame` or `reply_frame`.
    fn emit(&mut self, g: Frame) {
        if self.gated() {
            self.held.push(Held::Own(g, None));
        } else {
            self.put(g, None);
        }
    }

    /// Sends a frame of the link; while the port is held it waits as the link's pending frame
    /// (a newer one replaces it). False: it waits.
    fn emit_link(&mut self, l: &mut Link, mut g: Frame) -> bool {
        // a newer RR (a poll after T1, say) still asks for the frame a REJ waiting asks for,
        // as long as nothing has come in sequence since: it replaces it as a REJ
        let rej_waits = l
            .pending_ctl
            .as_ref()
            .is_some_and(|p| p.control == Control::S { kind: Supervisory::Rej, nr: l.vr });
        if let Control::S { kind: kind @ Supervisory::Rr, .. } = &mut g.control
            && rej_waits
        {
            *kind = Supervisory::Rej;
        }
        if self.gated() {
            l.pending_ctl = Some(g);
            return false;
        }
        // an S frame waiting is out of date: this one carries the newer N(R)
        if l.pending_ctl.as_ref().is_some_and(|p| matches!(p.control, Control::S { .. })) {
            l.pending_ctl = None;
        }
        self.put_link(l, g);
        true
    }

    /// `number`: for a short header (see [`Core::short_number`]).
    fn put(&mut self, mut g: Frame, number: Option<u16>) {
        // the short header has no place for the mark
        g.dama = self.master.is_some() && number.is_none();
        let raw = short::bytes(&g, number);
        self.put_raw(raw, g);
    }

    /// Sends a frame of the link, with a short header if that is agreed.
    fn put_link(&mut self, l: &mut Link, g: Frame) {
        let number = self.short_number(l, &g);
        l.short.told |= l.short.tell && g.cmd && g.pf;
        self.put(g, number);
        l.last_frame = self.sent;
    }

    /// Sends what is held without a link.
    fn send_held(&mut self) {
        for h in std::mem::take(&mut self.held) {
            match h {
                Held::Own(f, number) => self.put(f, number),
                Held::Raw(raw, f) => self.put_built(raw, f),
            }
        }
    }

    /// Sends a frame as it is; as a DAMA master one of our own with the mark.
    fn put_built(&mut self, mut raw: Vec<u8>, mut f: Frame) {
        let ours = |c| self.node.contains(c) || self.guests.contains(c) || self.is_own(c);
        if self.master.is_some() && ours(&f.src) {
            f.dama = true;
            raw[13] &= !0x20;
        }
        self.put_raw(raw, f);
    }

    fn put_raw(&mut self, raw: Vec<u8>, monitor: Frame) {
        if let Some(us) = self.send_byte_time() {
            let ms = ((raw.len() + HDLC_EXTRA) as u64 * us).div_ceil(1000);
            self.on_air_until = self.on_air_until.max(self.now) + ms;
        }
        if let Some(us) = self.byte_time() {
            let ms = ((raw.len() + HDLC_EXTRA) as u64 * us).div_ceil(1000);
            self.on_air_low = self.on_air_low.max(self.now) + ms;
        }
        self.outbox.push(raw);
        self.sent += 1;
        if self.monitoring {
            self.event_monitor(monitor, true);
        }
    }

    /// DAMA: the port is held by a master and has not been released by its poll; or it is the
    /// master and it is not its turn to send.
    fn gated(&self) -> bool {
        match &self.master {
            Some(m) => !m.open,
            None => !self.released && self.now < self.dama_until,
        }
    }

    /// DAMA: frames of the link from the other station mark it as a slave link or not (any
    /// frame type, FlexNet); a command with poll on a slave link releases the port.
    fn dama_rx(&mut self, l: &mut Link) {
        // a master is no one's slave
        l.dama = self.rx.dama && self.master.is_none();
        if l.dama {
            self.dama_until = self.now + DAMA_HOLD;
            l.dama_t = Timer::ms(DAMA_T1);
            if self.rx.cmd && self.rx.pf {
                self.released = true;
            }
        }
    }

    fn link_frame(l: &Link, cmd: bool, pf: bool, control: impl Into<Control>) -> Frame {
        Frame {
            dest: l.peer,
            src: l.my,
            via: l.via.clone(),
            control: control.into(),
            v2: true,
            cmd,
            pf,
            ..Frame::default()
        }
    }

    /// The I frame N(S) `ns` of the link with N(R) = V(R).
    fn i_frame(l: &Link, pf: bool, ns: u8, i: Info) -> Frame {
        let control = Control::I { ns, nr: l.vr };
        let f = Core::link_frame(l, true, pf, control);
        Frame { ext: l.ext, pid: i.pid, info: i.data, ..f }
    }

    /// An S command with poll of the link with N(R) = V(R).
    fn s_command(l: &Link, kind: Supervisory) -> Frame {
        let control = Control::S { kind, nr: l.vr };
        Frame { ext: l.ext, ..Core::link_frame(l, true, true, control) }
    }

    /// An S frame of the link with N(R) = V(R) as the response to the frame being processed
    /// (see `reply_frame`).
    fn s_reply(&self, l: &Link, kind: Supervisory) -> Frame {
        Frame { ext: l.ext, ..self.reply_frame(Some(l), Control::S { kind, nr: l.vr }) }
    }

    /// A response to the frame being processed: back on its path, final = its poll. Without a
    /// received frame: to the station of the link, without final.
    fn reply_frame(&self, l: Option<&Link>, control: impl Into<Control>) -> Frame {
        match l {
            Some(l) if !self.in_rx => Core::link_frame(l, false, false, control),
            _ => Frame {
                dest: self.rx.src,
                src: self.rx.dest,
                via: reverse_path(&self.rx.via),
                control: control.into(),
                v2: self.rx.v2,
                cmd: false,
                pf: self.rx.pf,
                ..Frame::default()
            },
        }
    }

    /// N(R) of the I or S frame being processed.
    fn rx_nr(&self) -> u8 {
        self.rx.nr().unwrap_or(0)
    }

    /// N(S) of the I frame being processed.
    fn rx_ns(&self) -> u8 {
        self.rx.ns().unwrap_or(0)
    }

    /// Also called when a frame is sent: T1 starts then, on a radio channel once what has
    /// been handed to the device can have been sent.
    fn set_t1(&self, l: &mut Link) {
        l.t1 = Timer::ms(l.it1 + self.send_left());
        l.t1_frame = l.last_frame;
        l.rested = 0;
        l.t3 = Timer::STOPPED;
    }

    /// The device has not told yet that the frame T1 waits for has gone out.
    fn unsent(&self, l: &Link) -> bool {
        self.gone.is_some_and(|gone| l.t1_frame > gone)
    }

    /// The device tells of its frames, and has some that have not gone out.
    fn holds_frames(&self) -> bool {
        self.gone.is_some_and(|gone| self.sent > gone)
    }

    /// Ms until what has been handed to the device can have gone out (estimated from the air
    /// time of the bytes; TXDELAY and waiting for the channel are not known).
    fn send_left(&self) -> u32 {
        (self.on_air_until.saturating_sub(self.now)).min(SEND_LEFT_MAX as u64) as u32
    }

    /// The same from the measured or known speed only: what the round trip measurement
    /// leaves out.
    fn send_left_low(&self) -> u32 {
        (self.on_air_low.saturating_sub(self.now)).min(SEND_LEFT_MAX as u64) as u32
    }

    fn clr_t1(&self, l: &mut Link) {
        l.t1 = Timer::STOPPED;
        l.tries = 0;
        l.outage = 0;
        self.set_t3(l);
    }

    fn set_t2(&self, l: &mut Link, rs_type: Supervisory) {
        l.rs_type = Some(rs_type);
        // a DAMA slave acknowledges only in the answer to the master's poll
        let times = if l.polls >= POLLS_ENOUGH { T2_POLLS } else { 1 };
        l.t2 = if l.dama {
            Timer::STOPPED
        } else {
            Timer::ms(self.params.t2.max(self.auto_t2(l) * times))
        };
    }

    /// µs a byte takes on the air: None without a radio channel, or (`Learn`) while too few
    /// samples have been taken.
    fn byte_time(&self) -> Option<u64> {
        match self.params.air {
            AirTime::Off => None,
            AirTime::Rate(bps) => Some(8_000_000 / bps.max(1) as u64),
            AirTime::Learn => {
                let n = self.air_n.min(AIR_SAMPLES);
                if n < 3 {
                    return None;
                }
                // the lower quarter: frames held back by the device or a pause of the other
                // station only make a sample longer
                let mut s = self.air;
                let s = &mut s[..n];
                s.sort_unstable();
                Some(s[n / 4] as u64)
            }
        }
    }

    /// µs a byte takes on the air for the estimate of when frames handed over have gone out:
    /// what has been measured from received bursts and from own acknowledged bursts, the
    /// shorter of the two; until then 1200 bit/s. None without a radio channel.
    fn send_byte_time(&self) -> Option<u64> {
        if self.params.air != AirTime::Learn {
            return self.byte_time();
        }
        let own = (self.own_air > 0).then_some(self.own_air as u64);
        match (self.byte_time(), own) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => Some(a.or(b).unwrap_or(US_UNKNOWN)),
        }
    }

    /// T2 from the air time of the channel: long enough for the next frame of the burst (as
    /// long as the longer of the last two received), so that the acknowledgement does not come
    /// after every frame; 0 before enough has been measured.
    fn auto_t2(&self, l: &Link) -> u32 {
        let us_per_byte = match self.byte_time() {
            Some(us) => us,
            None if self.params.air == AirTime::Off => return 0,
            None => return T2_LEARN_START,
        };
        let bytes = (l.rx_bytes.max(l.prev_bytes) + HDLC_EXTRA) as u64;
        let ms = us_per_byte * bytes * 5 / 4 / 1000 + 50;
        ms.min(T2_AUTO_MAX as u64) as u32
    }

    /// A burst of the link has been acknowledged whole (on a channel of unknown speed): it was
    /// on the air by now, which bounds the time per byte from above (TXDELAY, the wait for the
    /// channel and T2 of the other station make it longer); the smallest bound is kept. A burst
    /// repeated after T1 tells nothing, nor one after REJ (the acknowledgement may stand for
    /// an earlier copy that was collected).
    fn measure_burst(&mut self, l: &mut Link, acked: u8) {
        let Some(b) = l.burst.take() else { return };
        let whole = b.frames == acked as usize && !l.flags.dirty && !l.flags.one_by_one;
        if self.params.air != AirTime::Learn || !whole {
            return;
        }
        let us = ((self.now - b.at) * 1000 / b.bytes as u64).max(1) as u32;
        if us <= AIR_US_MAX && (self.own_air == 0 || us < self.own_air) {
            self.own_air = us;
        }
    }

    /// Notes an I frame of the link for the air time: two frames in sequence with nothing sent
    /// in between came back to back in one burst, the second one took the time between them.
    fn measure_air(&mut self, l: &mut Link) {
        let bytes = self.rx_len;
        if let Some(p) = l.last_i
            && self.rx_ns() == (p.ns + 1) & l.m()
            && self.sent == p.sent
        {
            let gap = self.now - p.at;
            let us = gap * 1000 / (bytes + HDLC_EXTRA) as u64;
            if gap <= AIR_GAP_MAX && (AIR_US_MIN..=AIR_US_MAX as u64).contains(&us) {
                self.air[self.air_n % AIR_SAMPLES] = us as u32;
                self.air_n += 1;
            }
        }
        l.last_i = Some(LastI { at: self.now, ns: self.rx_ns(), sent: self.sent });
        l.prev_bytes = l.rx_bytes;
        l.rx_bytes = bytes;
    }

    fn clr_t2(&self, l: &mut Link) {
        l.rs_type = None;
        l.t2 = Timer::STOPPED;
    }

    /// Sends the response waiting for T2 now (RNR in own busy), without final.
    fn flush_t2(&mut self, l: &mut Link) {
        let t = if l.flags.busy { Some(Supervisory::Rnr) } else { l.rs_type };
        let Some(t) = t else { return };
        l.ltxd_nr = l.vr;
        let f = Frame { cmd: false, pf: false, ..Core::s_command(l, t) };
        self.emit_link(l, f);
        self.clr_t2(l);
    }

    /// Before an I frame goes out: its N(R) acknowledges as an RR would, but a waiting REJ or
    /// an RNR of own busy would be lost with it (AX.25 2.2, 6.4.4.1 and 6.4.10); they go
    /// first.
    fn flush_t2_before_i(&mut self, l: &mut Link) {
        if l.rs_type.is_some_and(|t| t != Supervisory::Rr || l.flags.busy) {
            self.flush_t2(l);
        }
    }

    fn set_t3(&self, l: &mut Link) {
        l.t3 = Timer::ms(self.params.t3);
    }

    fn set_isrtt(&self, l: &mut Link) {
        let digis = l.via.iter().filter(|d| !d.repeated).count();
        l.srtt = (digis as u32 + 1) * l.irtt;
        l.it1 = A3 * l.srtt;
        l.rtt = 0;
    }

    fn clr_rtt(&self, l: &mut Link) {
        if l.rtt != 0 && !l.dama {
            if !l.flags.dirty {
                // from when the frame can have been sent, as T1
                l.rtt = l.rtt.saturating_sub(l.rtt_skip).clamp(RTT_MIN, RTT_MAX);
                l.srtt = (10 * l.srtt + l.rtt) / 11;
            } else if !(self.in_rx && self.rx.pf && !self.rx.cmd) {
                // The acknowledgement has come by itself after T1 had expired, not as the final
                // of the poll (which follows a lost one as well): no sample (which copy was
                // acknowledged is not known), but T1 was too short. It grows by a quarter, so
                // that a round trip longer than T1 gives samples again (TheFirmware keeps T1,
                // and every burst then gets a poll).
                l.srtt = (l.srtt + l.srtt / 4).min(RTT_MAX);
            }
            l.it1 = A3 * l.srtt;
        }
        l.rtt = 0;
        l.flags.dirty = false;
    }

    fn res_lnk(&self, l: &mut Link) {
        l.vs = 0;
        l.rtt = 0;
        l.vr = 0;
        l.ltxd_nr = 0;
        l.va = 0;
        l.flags = Flags::default();
        l.srtt = l.irtt;
        l.sent_once = 0;
        l.clear_collector();
        self.clr_t1(l);
        self.clr_t2(l);
    }

    /// Clears the link; the state remains until the state table sets it.
    fn clr_lnk(&self, l: &mut Link) {
        self.res_lnk(l);
        l.rcvd_list.clear();
        l.send_list.clear();
        l.sent_once = 0;
        l.t3 = Timer::STOPPED;
        l.dama = false;
        l.pending_ctl = None;
    }

    /// Link reset (SABM or UA on a connected link): what has been received still goes to the
    /// old connection. With I frames outstanding what waits to be sent is dropped with them;
    /// with all acknowledged it goes out on the link set up again (AX.25 2.2, C4.4). Own busy
    /// remains; `process` ends it. A disconnect requested after the data remains too: `process`
    /// sends the DISC once the data has gone.
    fn reset_data(&mut self, l: &mut Link) {
        self.deliver(l, true);
        let keep = l.flags.kept_on_reset();
        if l.vs != l.va {
            l.send_list.clear();
        }
        self.res_lnk(l);
        l.flags = keep;
    }

    /// Counts the I frame at `i` in the list to send going out, for the link and the port.
    fn count_sent(&mut self, l: &mut Link, i: usize) {
        self.counts.i_sent += 1;
        self.counts.i_resent += u64::from(l.count_sent(i));
    }

    /// Takes the data of an I frame received in sequence.
    fn take_data(&mut self, l: &mut Link, info: Vec<u8>, pid: u8) {
        self.counts.i_received += 1;
        take_data(l, info, pid);
    }

    /// A poll (SABM, DISC, FRMR) has got no answer. False: it was the last one, the link has
    /// ended.
    fn unanswered(&mut self, l: &mut Link) -> bool {
        l.tries += 1;
        // in information transfer a fade shorter than @L does not end the link
        let holding = l.state >= State::InfoTransfer && l.outage < self.params.min_outage;
        if l.n2 == 0 || l.tries < l.n2 || holding {
            return true;
        }
        l.tries = 0;
        if l.state == State::DisconnectRequest {
            // the DISC has gone N2 times without an answer: the link ends as asked, without
            // another DISC (AX.25 2.2, awaiting release; TheFirmware and Delphi send one more
            // and report a link failure)
            self.end_keeping_disc(l, Reason::Normal);
        } else {
            // what has been received (and acknowledged) still goes to the host
            self.deliver(l, true);
            self.counts.failures += u64::from(l.state >= State::InfoTransfer);
            self.send_command_u(l, Unnumbered::Disc);
            self.end_keeping_disc(l, Reason::LinkFailure);
        }
        false
    }

    fn mclrlk(&mut self, l: &mut Link) {
        self.event_reason(l, Reason::Normal);
        self.clr_lnk(l);
    }

    /// Ends the link; a DISC held while the port is held stays and goes out when the port is
    /// released, after the link has gone (see [`Engine::purge`]).
    fn end_keeping_disc(&mut self, l: &mut Link, reason: Reason) {
        let disc = l.pending_ctl.take().filter(|f| f.kind() == FrameKind::DISC);
        self.event_reason(l, reason);
        self.clr_lnk(l);
        l.pending_ctl = disc;
        l.state = State::Disconnected;
    }

    fn disc(&mut self, l: &mut Link) {
        self.res_lnk(l);
        self.send_command_u(l, Unnumbered::Disc);
        l.state = State::DisconnectRequest;
    }

    fn send_s(&mut self, l: &mut Link, s_type: Supervisory, command: bool) {
        // a DAMA slave does not poll: the master's poll asks for its state
        if command && l.dama {
            return;
        }
        // The answer to a poll stands for any waiting response (the poller repeats from its
        // N(R)). A poll of our own would lose a waiting REJ: the poll is the REJ command (AX.25
        // 2.2, 4.3.2.3), one frame, which also survives a port held under DAMA, where a link
        // keeps only its latest frame. An RNR poll tells own busy itself.
        let s_type = if command && s_type == Supervisory::Rr && l.rs_type == Some(Supervisory::Rej)
        {
            Supervisory::Rej
        } else {
            s_type
        };
        self.clr_t2(l);
        l.ltxd_nr = l.vr;
        if command {
            let f = Core::s_command(l, s_type);
            let sent = self.emit_link(l, f);
            self.t1_for(l, sent);
        } else {
            let f = self.s_reply(l, s_type);
            self.emit_link(l, f);
        }
    }

    /// T1 for a frame of the link that waits for an answer: it starts when the frame goes
    /// out, for one held while the port is held when the port is released (see `process`);
    /// T1 expiring meanwhile would count tries for a frame that has not been sent.
    fn t1_for(&self, l: &mut Link, sent: bool) {
        if sent {
            self.set_t1(l);
        } else {
            l.t1 = Timer::STOPPED;
            l.t3 = Timer::STOPPED;
        }
    }

    fn send_reply_u(&mut self, l: Option<&mut Link>, u: Unnumbered) {
        let mut f = self.reply_frame(l.as_deref(), u);
        match l {
            Some(l) => {
                if u == Unnumbered::Ua && self.in_rx && self.rx.kind() == FrameKind::SABM {
                    f.info = self.ua_info(l);
                }
                self.emit_link(l, f);
            }
            None => self.emit(f),
        }
    }

    /// SABM or DISC; without poll on a DAMA slave link or while the port is held (FlexNet).
    fn send_command_u(&mut self, l: &mut Link, u: Unnumbered) {
        let master = self.master.is_some() && self.gated();
        let poll = !(l.dama || self.now < self.dama_until || master);
        l.u_poll = poll;
        let mut f = Core::link_frame(l, true, poll, u);
        if u == Unnumbered::Sabm {
            f.info = self.sabm_info(l);
        }
        let sent = self.emit_link(l, f);
        self.t1_for(l, sent);
    }

    fn send_frmr(&mut self, l: &mut Link) {
        let mut f = self.reply_frame(Some(l), Unnumbered::Frmr);
        f.info = l.frmr.to_vec();
        let sent = self.emit_link(l, f);
        self.t1_for(l, sent);
    }

    /// FRMR for the frame being processed; ZYXW: $01 control field invalid, $03 info field not
    /// allowed, $04 info field too long, $08 N(R) invalid.
    fn sd_frmr(&mut self, l: &mut Link, zyxw: u8) {
        if l.state >= State::InfoTransfer && l.ext {
            self.reset_link(l);
        } else if l.state >= State::InfoTransfer {
            l.frmr[0] = self.rx_ctl;
            l.frmr[1] = (l.vr << 5) | (l.vs << 1);
            if !self.rx.cmd {
                l.frmr[1] |= 0x10;
            }
            l.frmr[2] = zyxw;
            l.state = State::FrameReject;
            self.clr_t1(l);
            // an acknowledgement waiting would go out in the frame reject state
            self.clr_t2(l);
            self.new_event(EventKind::FrameReject { remote: false, frmr: l.frmr }, Some(l));
            self.send_frmr(l);
        }
    }

    /// Sends up to `max` I frames from the start of the send list (V(S) = V(A)); `poll`: the
    /// last one with poll.
    fn sdi(&mut self, l: &mut Link, max: usize, poll: bool) {
        // a held port sends I frames only when the master's poll releases it
        if self.gated() {
            return;
        }
        if max > 0 && !l.send_list.is_empty() {
            self.flush_t2_before_i(l);
        }
        let mut n = 0;
        while n < l.send_list.len() && n < max {
            let ns = l.vs;
            l.ltxd_nr = l.vr;
            l.vs = (l.vs + 1) & l.m();
            let last = n + 1 == max || n + 1 == l.send_list.len();
            if last && l.rtt == 0 {
                l.rtt_nr = l.vs;
            }
            let f = Core::i_frame(l, poll && last, ns, l.send_list[n].clone());
            self.count_sent(l, n);
            if n == 0 {
                l.burst = Some(Burst { at: self.now, bytes: 0, frames: 0 });
            }
            let head = self.short_number(l, &f).map_or(17 + 7 * f.via.len(), |_| 9);
            if let Some(b) = &mut l.burst {
                b.bytes += f.info.len() + head + HDLC_EXTRA;
                b.frames += 1;
            }
            self.put_link(l, f);
            if last {
                self.set_t1(l);
                // a DAMA slave sends when polled and its timers rest: no round trip to measure
                if l.rtt == 0 && !l.dama {
                    l.rtt = 1;
                    l.rtt_skip = self.send_left_low();
                    l.rtt_frame = l.last_frame;
                }
            }
            self.clr_t2(l);
            l.t3 = Timer::STOPPED;
            n += 1;
        }
    }

    /// After REJ: the first unacknowledged frame again, then one at a time.
    fn sdoi(&mut self, l: &mut Link) {
        l.rtt = 0;
        // a DAMA master waits for the final
        if l.vs != l.va && self.master.is_none() {
            l.flags.one_by_one = true;
            l.old_vs = l.vs;
            l.vs = l.va;
            self.sdi(l, 1, false);
            l.vs = l.old_vs;
        }
    }

    /// T1 expired: a short I frame with poll instead of RR, if it is the only one outstanding
    /// (for a DAMA master the oldest).
    fn sdi_poll(&mut self, l: &mut Link) {
        let ipoll = match self.master {
            Some(_) => self.params.ipoll.min(master::POLL_INFO + 1),
            None => self.params.ipoll,
        };
        let short = !self.gated() && l.send_list.front().is_some_and(|i| i.data.len() < ipoll);
        let only = self.master.is_some() || l.vs.wrapping_sub(l.va) & l.m() <= 1;
        if short && only && l.tries < 3 {
            self.flush_t2_before_i(l);
            l.ltxd_nr = l.vr;
            let f = Core::i_frame(l, true, l.va, l.send_list[0].clone());
            self.count_sent(l, 0);
            self.put_link(l, f);
            // with nothing outstanding the frame is new: V(S) covers it, so that the final
            // can acknowledge it
            if l.vs == l.va {
                l.vs = (l.va + 1) & l.m();
            }
            self.set_t1(l);
            self.clr_t2(l);
            l.t3 = Timer::STOPPED;
        } else {
            self.send_s(l, Supervisory::Rr, true);
        }
    }

    /// Takes over the N(R) of the frame being processed. False: invalid, FRMR sent.
    fn srxd_nr(&mut self, l: &mut Link) -> bool {
        if l.state < State::InfoTransfer {
            return true;
        }
        let outstd = l.vs.wrapping_sub(l.va) & l.m();
        let mut new_ok = self.rx_nr().wrapping_sub(l.va) & l.m();
        if outstd != 0 && new_ok != 0 {
            if new_ok <= outstd {
                // The round trip measurement ends when the frame it was started with is
                // acknowledged (TheFirmware compares the other way round).
                // before the measurement ends, which forgets that T1 has expired
                if new_ok == outstd {
                    self.measure_burst(l, outstd);
                }
                if new_ok >= (l.rtt_nr.wrapping_sub(l.va) & l.m()) {
                    self.clr_rtt(l);
                }
                l.va = self.rx_nr();
                self.clr_t1(l);
                let max = self.k_max(l);
                l.k = match self.params.window {
                    Window::Fixed => l.k,
                    _ if new_ok == outstd => (l.k + 1).min(max),
                    Window::Grow => l.k,
                    Window::Adapt => (new_ok as u32 + 1).min(max),
                };
                if new_ok != outstd {
                    if l.flags.one_by_one {
                        l.vs = self.rx_nr();
                    } else {
                        self.set_t1(l);
                    }
                } else {
                    l.flags.one_by_one = false;
                }
                while new_ok > 0 && l.send_list.pop_front().is_some() {
                    l.sent_once = l.sent_once.saturating_sub(1);
                    new_ok -= 1;
                }
            } else {
                self.sd_frmr(l, 0x08);
                return false;
            }
        }
        // a DAMA master's poll stands for the final of the slave's own poll (FlexNet), an I
        // frame with poll as well as an S frame
        let master_poll = l.dama && self.rx.cmd;
        // a second final (two polls waited for the channel) does not send the burst again; a
        // SREJ with final names the frame that is missing
        let final_due = l.is_wait_ack() || self.rx.kind() == FrameKind::SREJ;
        if self.rx.pf && !self.rx.cmd {
            l.flags.restored = false;
        }
        if self.rx.pf && (master_poll || !self.rx.cmd && final_due) {
            self.clr_t1(l);
            l.rtt = 0;
            l.flags.dirty = false;
            l.vs = l.va;
        } else if l.is_wait_ack() && !l.t1.is_running() && l.pending_ctl.is_none() {
            // a poll held under DAMA starts T1 when it goes out
            self.set_t1(l);
        }
        true
    }

    fn is_nxt_i(&mut self, l: &mut Link) -> NextI {
        if l.state < State::InfoTransfer {
            return NextI::Take;
        }
        let ns = self.rx_ns();
        if ns == l.vr {
            if l.ltxd_nr.wrapping_sub(1) & l.m() != ns {
                l.vr = (ns + 1) & l.m();
                return NextI::Take;
            }
            self.sd_frmr(l, 0x01);
            return NextI::Discard;
        }
        // A new frame lies at most 6 (modulo 128: 126) ahead of V(R): the other station sends
        // at most 7 (127) beyond the N(R) we sent last. Further ahead is an old frame sent
        // again.
        let ahead = (ns.wrapping_sub(l.vr) & l.m()) as u32;
        let lag = (l.vr.wrapping_sub(l.ltxd_nr) & l.m()) as u32;
        // Old frames repeated after a REJ can still look new by their number; they carry what
        // was taken with this N(S) before (FlexNet checks the same). After a restart what was
        // taken is not known at first.
        let took = l.took[ns as usize];
        let old = ahead + lag > l.m() as u32 - 1
            || took == fingerprint(&self.rx.info, self.rx.pid)
            || l.flags.restored && took == 0;
        // An old frame sent again (our acknowledgement was lost) is acknowledged with an RR (RNR
        // in own busy), not a REJ, which would have the frames sent since repeated as well. It
        // leaves the state as it is, and an answer already waiting for T2 (a REJ, say) stays. A
        // gap gets the REJ.
        let st = l.state as usize;
        match (old, self.rx.pf) {
            (true, true) => self.do_action(l, POLL_ACTS[st]),
            // (T2 of a waiting answer starts again, as with any frame of the burst: an RR of its
            // own just before the final has LinBPQ send the next burst twice)
            (true, false) => match l.rs_type {
                Some(waits) => self.set_t2(l, waits),
                None => self.do_action(l, STBL01A[st]),
            },
            (false, true) => self.stma(l, &STB26B_A, &STBL26S),
            (false, false) => self.stma(l, &STBL26A, &STBL26S),
        }
        if old {
            self.counts.i_repeated += 1;
            return NextI::Discard;
        }
        NextI::Collect
    }

    fn deliver(&mut self, l: &mut Link, all: bool) {
        while all || l.host_room > 0 {
            let Some(Info { pid, data }) = l.rcvd_list.pop_front() else { break };
            let kind =
                if l.node { EventKind::NodeData { pid, data } } else { EventKind::Data(data) };
            self.new_event(kind, Some(l));
            l.host_room -= 1;
        }
    }

    fn stma(&mut self, l: &mut Link, acts: &Acts, next: &Next) {
        self.do_action(l, acts[l.state as usize]);
        l.state = next[l.state as usize];
    }

    fn do_action(&mut self, l: &mut Link, a: Action) {
        match a {
            Action::Null => {}
            // a DISC held for the master's poll answers the poll itself: a DM before it would
            // tell the master that the link has gone already
            Action::Dm if l.pending_ctl.as_ref().is_some_and(|p| p.kind() == FrameKind::DISC) => {}
            Action::Dm => self.send_reply_u(Some(l), Unnumbered::Dm),
            Action::Ua => self.send_reply_u(Some(l), Unnumbered::Ua),
            Action::Frmr => self.send_frmr(l),
            Action::RrRes => self.send_s(l, Supervisory::Rr, false),
            Action::RnrRes => self.send_s(l, Supervisory::Rnr, false),
            Action::RejRes => self.send_s(l, Supervisory::Rej, false),
            Action::T2Rr => self.set_t2(l, Supervisory::Rr),
            Action::T2Rnr => self.set_t2(l, Supervisory::Rnr),
            Action::T2Rej => self.set_t2(l, Supervisory::Rej),
            Action::RrCmd => self.send_s(l, Supervisory::Rr, true),
            Action::RnrCmd => self.send_s(l, Supervisory::Rnr, true),
            Action::Sabm => {
                // An own SABME not answered twice: SABM, which a station before AX.25 2.2 that
                // ignores SABME answers.
                if l.ext && l.state == State::LinkSetup && l.tries >= 2 && !l.resetting {
                    self.set_modulo(l, false);
                    l.no_sabme = true;
                } else {
                    // a station may ignore a SABM with an information field
                    l.short.plain = l.tries >= 2 && l.tries.is_multiple_of(2);
                }
                self.send_command_u(l, if l.ext { Unnumbered::Sabme } else { Unnumbered::Sabm })
            }
            Action::Disc => self.send_command_u(l, Unnumbered::Disc),
            Action::IPoll => self.sdi_poll(l),
        }
    }
}

/// A frame held for the link as it goes out now: with the current N(R).
fn up_to_date(l: &mut Link, mut f: Frame) -> Frame {
    if let Control::S { kind, nr } = &mut f.control {
        // a REJ whose frame has come in sequence since is out of date
        if *kind == Supervisory::Rej && *nr != l.vr {
            *kind = Supervisory::Rr;
        }
        // acknowledges what has come since
        *nr = l.vr;
        l.ltxd_nr = l.vr;
    }
    f
}

/// The data of an I frame taken in sequence: text goes to the host (on a link of the node every
/// PID), and so does a longer data unit sent in segments (PID 0x08, AX.25 2.2, 6.6) once it is
/// whole, if it is text. The
/// first segment has the header F*128 + segments to come and the PID of the whole, the others
/// the header only. A segment missing, or another frame between them, loses the whole.
fn take_data(l: &mut Link, info: Vec<u8>, pid: u8) {
    l.i_received = l.i_received.wrapping_add(1);
    if pid != PID_SEGMENT {
        l.seg = None;
        if l.node || pid == PID_TEXT {
            l.rcvd_list.push_back(Info { pid, data: info });
        }
        return;
    }
    let Some((&h, rest)) = info.split_first() else {
        l.seg = None;
        return;
    };
    let left = h & 0x7F;
    if h & 0x80 != 0 {
        l.seg = rest.split_first().map(|(&p, d)| (d.to_vec(), p, left));
    } else {
        match &mut l.seg {
            Some((d, _, n)) if *n == left + 1 => {
                d.extend_from_slice(rest);
                *n = left;
            }
            _ => l.seg = None,
        }
    }
    if let Some((_, _, 0)) = l.seg
        && let Some((data, pid, _)) = l.seg.take()
        && (l.node || pid == PID_TEXT)
    {
        l.rcvd_list.push_back(Info { pid, data });
    }
}

/// A burst of I frames handed to the device: when, and how many bytes on the air.
#[derive(Clone, Copy, Debug)]
struct Burst {
    at: u64,
    bytes: usize,
    frames: usize,
}

/// FNV-1a over PID and info of an I frame, never 0.
fn fingerprint(info: &[u8], pid: u8) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in std::iter::once(&pid).chain(info) {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h | 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A link from DB0TST to DG1FAZ in information transfer with one I frame sent.
    fn engine_with_sent_frame(p: Params) -> Engine {
        let mut e = Engine::new();
        e.set_params(p);
        e.set_own_calls(&["DB0TST"]);
        let sabm = Frame {
            src: Callsign::parse("DG1FAZ").unwrap(),
            dest: Callsign::parse("DB0TST").unwrap(),
            control: Control::U(Unnumbered::Sabm),
            pf: true,
            cmd: true,
            v2: true,
            ..Frame::default()
        };
        e.input(&sabm.encode());
        let h = e.take_events().iter().find(|ev| ev.kind == EventKind::Incoming).unwrap().handle;
        e.accept(h);
        assert!(e.send_data(h, b"x"));
        e.process();
        e
    }

    #[test]
    fn round_trip_time_saturates() {
        // N2 = 0 and a station that no longer answers: the measurement runs for ever
        let mut e = engine_with_sent_frame(Params { n2: 0, ..Params::default() });
        assert_eq!(e.links[0].rtt, 1);
        // 50 days
        for _ in 0..1200 {
            e.advance(3_600_000);
            e.take_outbox();
        }
        assert_eq!(e.links.len(), 1, "the link stays");
        assert_eq!(e.links[0].rtt, u32::MAX);
    }
}
