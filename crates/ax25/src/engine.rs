//! The link engine: state tables, timers, sending and receiving, host side.

use std::collections::VecDeque;
use std::fmt;

use crate::frame::{
    CTL_DISC, CTL_DM, CTL_FRMR, CTL_PF, CTL_REJ, CTL_RNR, CTL_RR, CTL_SABM, CTL_SABME, CTL_TEST,
    CTL_UA, CTL_UI, CTL_XID, Callsign, Digi, Frame, FrameKind, MAX_INFO, PID_SEGMENT, PID_TEXT,
    is_numbered, parse_path, reverse_path, same_path, via_to_string,
};
use crate::params::{AirTime, Params, Version, Window};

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

const STATES: [State; 16] = [
    State::Disconnected,
    State::LinkSetup,
    State::FrameReject,
    State::DisconnectRequest,
    State::InfoTransfer,
    State::RejSent,
    State::WaitAck,
    State::DeviceBusy,
    State::RemoteBusy,
    State::BothBusy,
    State::WaitAckDeviceBusy,
    State::WaitAckRemoteBusy,
    State::WaitAckBothBusy,
    State::RejSentDeviceBusy,
    State::RejSentRemoteBusy,
    State::RejSentBothBusy,
];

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

// link flags
const LF_FIRCVD: u8 = 0x01; // an I frame has been received on this link
const LF_DIRTY: u8 = 0x02; // T1 expired: the running round trip measurement is invalid
const LF_MAXF1: u8 = 0x04; // after REJ: one I frame at a time
const LF_BUSY: u8 = 0x08; // own busy
const LF_DSLE: u8 = 0x10; // disconnect when everything has been sent
const LF_PEERUP: u8 = 0x20; // an I or S frame came in information transfer: the other station
// has the UA, a SABM from it is a link reset and not a repeated SABM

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
/// µs per byte of a radio channel whose speed has not been measured yet: 1200 bit/s.
const US_UNKNOWN: u64 = 6667;
/// What has been handed to the device adds at most this much to T1 (ms).
const SEND_LEFT_MAX: u32 = 60_000;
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

// actions of the state tables
const A_NULL: u8 = 0;
const A_DM: u8 = 1; // DM response
const A_UA: u8 = 2; // UA response
const A_FRMR: u8 = 3; // FRMR again
const A_RRR: u8 = 4; // RR response
const A_RNRR: u8 = 5; // RNR response
const A_REJR: u8 = 6; // REJ response
const A_T2RR: u8 = 7; // RR response after T2
const A_T2RNR: u8 = 8; // RNR response after T2
const A_T2REJ: u8 = 9; // REJ response after T2
const A_RRC: u8 = 10; // RR command with poll
const A_RNRC: u8 = 11; // RNR command with poll
const A_SABM: u8 = 12;
const A_DISC: u8 = 13;
const A_IPOLL: u8 = 14; // poll with an I frame or RR command

type Row = [u8; 16];

const NO_ACTS: Row = [0; 16];
const ALL_ZERO: Row = [0; 16];

// I frame with poll; RR, REJ and RNR commands with poll
#[rustfmt::skip]
const POLL_ACTS: Row = [A_DM, A_NULL, A_FRMR, A_DM, A_RRR, A_RRR, A_RRR, A_RNRR, A_RRR, A_RNRR, A_RNRR, A_RRR, A_RNRR, A_RNRR, A_RRR, A_RNRR];
// I frame without poll
#[rustfmt::skip]
const STBL01A: Row = [A_NULL, A_NULL, A_NULL, A_NULL, A_T2RR, A_T2RR, A_T2RR, A_T2RNR, A_T2RR, A_T2RNR, A_T2RNR, A_T2RR, A_T2RNR, A_T2RNR, A_T2RR, A_T2RNR];
const STBL00S: Row = [0, 1, 2, 3, 4, 4, 6, 7, 8, 9, 10, 11, 12, 13, 8, 15];
// RR or REJ: command (with poll: POLL_ACTS), response without final
const STBL02S: Row = [0, 1, 2, 3, 4, 5, 6, 7, 4, 7, 10, 6, 10, 13, 5, 13];
// RR or REJ response with final
const STBL10S: Row = [0, 1, 2, 3, 4, 5, 4, 7, 4, 7, 7, 4, 7, 13, 5, 13];
// RNR: command (with poll: POLL_ACTS), response without final
const STBL06S: Row = [0, 1, 2, 3, 8, 14, 11, 9, 8, 9, 12, 11, 12, 15, 14, 15];
// RNR response with final
const STBL14S: Row = [0, 1, 2, 3, 8, 14, 8, 9, 8, 9, 9, 8, 9, 15, 14, 15];
// SABM
const STBL08A: Row = [A_UA; 16];
const STBL08S: Row = [4, 4, 4, 0, 4, 4, 4, 7, 4, 7, 7, 4, 7, 7, 4, 7];
// DISC
#[rustfmt::skip]
const STBL09A: Row = [A_DM, A_DM, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA];
// UA
#[rustfmt::skip]
const STBL16A: Row = [A_NULL, A_NULL, A_NULL, A_NULL, A_NULL, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM];
const STBL16S: Row = [0, 4, 2, 0, 4, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
// FRMR
#[rustfmt::skip]
const STBL18A: Row = [A_NULL, A_NULL, A_SABM, A_NULL, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM];
const STBL18S: Row = [0, 1, 1, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
// own busy begins
const STBL21S: Row = [0, 1, 2, 3, 7, 13, 10, 7, 9, 9, 10, 12, 12, 13, 15, 15];
// own busy ends; while a poll is outstanding (wait ack) an RR response, as only one poll may
// be outstanding (AX.25 2.2, 4.2.1; TheFirmware polls again). The RR poll waits for its final
// before I frames go out (TheFirmware goes on sending: a final that does not acknowledge
// them sends them again).
#[rustfmt::skip]
const STBL22A: Row = [A_NULL, A_NULL, A_NULL, A_NULL, A_NULL, A_NULL, A_NULL, A_RRC, A_NULL, A_RRC, A_RRR, A_NULL, A_RRR, A_RRC, A_NULL, A_RRC];
const STBL22S: Row = [0, 1, 2, 3, 4, 5, 6, 6, 8, 11, 6, 11, 11, 6, 14, 11];
// T1 expired
#[rustfmt::skip]
const STBL23A: Row = [A_NULL, A_SABM, A_FRMR, A_DISC, A_IPOLL, A_IPOLL, A_IPOLL, A_RNRC, A_RRC, A_RNRC, A_RNRC, A_RRC, A_RNRC, A_RNRC, A_RRC, A_RNRC];
const STBL23S: Row = [0, 1, 2, 3, 6, 6, 6, 10, 11, 12, 10, 11, 12, 10, 11, 12];
// T3 expired (new states as STBL23S)
#[rustfmt::skip]
const STBL24A: Row = [A_NULL, A_SABM, A_FRMR, A_DISC, A_RRC, A_RRC, A_NULL, A_RNRC, A_RRC, A_RNRC, A_NULL, A_NULL, A_NULL, A_RNRC, A_RRC, A_RNRC];
// I frame out of sequence, without and with poll
#[rustfmt::skip]
const STBL26A: Row = [A_NULL, A_NULL, A_NULL, A_NULL, A_T2REJ, A_NULL, A_NULL, A_T2RNR, A_T2REJ, A_T2RNR, A_NULL, A_NULL, A_NULL, A_T2RNR, A_NULL, A_T2RNR];
#[rustfmt::skip]
const STB26B_A: Row = [A_DM, A_NULL, A_FRMR, A_DM, A_REJR, A_REJR, A_REJR, A_RNRR, A_REJR, A_RNRR, A_RNRR, A_REJR, A_RNRR, A_RNRR, A_REJR, A_RNRR];
const STBL26S: Row = [0, 1, 2, 3, 5, 5, 6, 7, 14, 9, 10, 11, 12, 13, 14, 15];

/// What to do with a received I frame.
#[derive(PartialEq, Eq)]
enum NextI {
    Discard,
    /// The expected one (or no information transfer).
    Take,
    /// Into the frame collector.
    Collect,
}

struct Link {
    handle: u32,
    state: State,
    /// Incoming SABM, not yet answered.
    pending: bool,
    pending_pf: bool,
    my: Callsign,
    peer: Callsign,
    /// Towards the other station.
    via: Vec<Digi>,
    vs: u8,
    vr: u8,
    va: u8,
    ltxd_nr: u8,
    old_vs: u8,
    rtt_nr: u8,
    /// Ms of the round trip measurement before the frame could have gone out.
    rtt_skip: u32,
    flags: u8,
    // remaining ms, 0 = off
    t1: u32,
    t2: u32,
    t3: u32,
    rtt: u32,
    srtt: u32,
    irtt: u32,
    it1: u32,
    tries: u32,
    /// ms since the first unanswered poll (while `tries` > 0).
    outage: u32,
    n2: u32,
    k: u32,
    /// Response to send when T2 expires; 0 = none.
    rs_type: u8,
    frmr: [u8; 3],
    /// I frames: the unacknowledged ones first, then the unsent.
    send_list: VecDeque<Vec<u8>>,
    /// Received, not yet passed to the host.
    rcvd_list: VecDeque<Vec<u8>>,
    /// Frame collector: I frames received out of sequence (info and PID) by N(S).
    coll: Vec<Option<(Vec<u8>, u8)>>,
    /// Fingerprint of the last I frame taken with this N(S) (0: none): a repeated old frame
    /// does not go into the collector.
    took: Vec<u64>,
    /// AX.25 2.2 with modulo 128 (set up with SABME).
    ext: bool,
    /// An own reset of a 2.2 link (instead of an FRMR) waits for its UA: no CONNECTED then.
    resetting: bool,
    /// Our XID command waits for its answer.
    xid_sent: bool,
    /// The other station's window (k) and I field length (N1) from XID.
    peer_k: u32,
    peer_n1: usize,
    /// Segments of a longer data unit received so far: data, PID, segments still to come.
    seg: Option<(Vec<u8>, u8, u8)>,
    /// Frames the host still takes.
    host_room: i64,
    /// The last I frame received, for the air time.
    last_i: Option<LastI>,
    /// The burst of I frames handed over last, while it is not acknowledged whole.
    burst: Option<Burst>,
    /// Length of the last two I frames received.
    rx_bytes: usize,
    prev_bytes: usize,
    /// DAMA slave: the other station is a DAMA master (its frames carry the DAMA bit).
    dama: bool,
    /// DAMA slave: ms until the link works without DAMA again unless the master is heard.
    dama_t: u32,
    /// The S or U frame waiting while the port is held (the latest one); an S frame gets the
    /// current N(R) when it goes out.
    pending_ctl: Option<Frame>,
    /// The last SABM or DISC went with poll: only a DM with final answers it.
    u_poll: bool,
    /// How many frames at the start of `send_list` have gone out at least once.
    sent_once: usize,
    /// Counters for the host ([`LinkInfo`]).
    i_sent: u32,
    i_resent: u32,
    i_received: u32,
    rejects: u32,
}

/// An I frame received: when (ms), its N(S), and the frames sent until then.
#[derive(Clone, Copy)]
struct LastI {
    at: u64,
    ns: u8,
    sent: u64,
}

impl Link {
    fn new(my: Callsign, peer: Callsign, via: Vec<Digi>) -> Link {
        Link {
            handle: 0,
            state: State::Disconnected,
            pending: false,
            pending_pf: false,
            my,
            peer,
            via,
            vs: 0,
            vr: 0,
            va: 0,
            ltxd_nr: 0,
            old_vs: 0,
            rtt_nr: 0,
            rtt_skip: 0,
            flags: 0,
            t1: 0,
            t2: 0,
            t3: 0,
            rtt: 0,
            srtt: 0,
            irtt: 0,
            it1: 0,
            tries: 0,
            outage: 0,
            n2: 0,
            k: 0,
            rs_type: 0,
            frmr: [0; 3],
            send_list: VecDeque::new(),
            rcvd_list: VecDeque::new(),
            coll: vec![None; 8],
            took: vec![0; 8],
            ext: false,
            resetting: false,
            xid_sent: false,
            peer_k: 127,
            peer_n1: MAX_INFO,
            seg: None,
            host_room: 16,
            last_i: None,
            burst: None,
            rx_bytes: 0,
            prev_bytes: 0,
            dama: false,
            dama_t: 0,
            pending_ctl: None,
            u_poll: false,
            sent_once: 0,
            i_sent: 0,
            i_resent: 0,
            i_received: 0,
            rejects: 0,
        }
    }

    /// Counts the I frame at `i` in `send_list` going out: again if it has gone out before.
    fn count_sent(&mut self, i: usize) {
        self.i_sent = self.i_sent.wrapping_add(1);
        if i < self.sent_once {
            self.i_resent = self.i_resent.wrapping_add(1);
        } else {
            self.sent_once = i + 1;
        }
    }

    /// The mask of sequence numbers: 7 (modulo 8) or 127 (modulo 128).
    fn m(&self) -> u8 {
        if self.ext { 0x7F } else { 0x07 }
    }

    /// Empties the frame collector (one place per sequence number) and the segments.
    fn clear_collector(&mut self) {
        let n = self.m() as usize + 1;
        self.coll = vec![None; n];
        self.took = vec![0; n];
        self.seg = None;
    }

    fn path(&self) -> String {
        let mut s = self.peer.to_string();
        if !self.via.is_empty() {
            s.push(' ');
            s.push_str(&via_to_string(&self.via, false));
        }
        s
    }

    /// A DAMA slave link whose timers rest while the master polls; not once its DISC is due:
    /// the master polls no link it has cleared, so T1 repeats the DISC.
    fn slave(&self) -> bool {
        self.dama && self.state != State::DisconnectRequest
    }

    fn is_wait_ack(&self) -> bool {
        matches!(
            self.state,
            State::WaitAck
                | State::WaitAckDeviceBusy
                | State::WaitAckRemoteBusy
                | State::WaitAckBothBusy
        )
    }
}

/// Everything of the engine but the link table, so that a link and the rest can be borrowed
/// at the same time.
struct Core {
    params: Params,
    own: Vec<Callsign>,
    next_handle: u32,
    monitoring: bool,
    outbox: Vec<Vec<u8>>,
    events: Vec<Event>,
    /// The frame being processed, valid while `in_rx`.
    rx: Frame,
    in_rx: bool,
    /// Links in the table when the frame came in.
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
    /// Frames without a link (UI, answers, digipeated) held while the port is held, and their
    /// monitor frame.
    held: Vec<(Vec<u8>, Frame)>,
    /// DAMA, digipeater on a held port: the station the master has polled through us, the
    /// master, and until when (ms) the station's frames to the master are repeated at once.
    digi_answer: Option<(Callsign, Callsign, u64)>,
    /// The longest I or UI field the transport carries (at most [`MAX_INFO`]).
    max_info: usize,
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
///   `@V 2` send SABME and fall back to SABM after an FRMR, a DM or two SABME without answer;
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
/// * An old I frame sent again (our acknowledgement was lost) gets an RR (with final if it
///   polls; after T2 otherwise, unless a REJ or RNR waits already), not a REJ: a REJ would
///   have the other station repeat the frames sent since as well (as HamTerm does;
///   TheFirmware answers with REJ). A frame after a gap still gets the REJ.
/// * In information transfer a link fails after N2 tries only when the other station has not
///   answered for `@L` (default 90 s, as FlexNet); past N2, T1 grows by 1/8 per poll up to
///   30 s. `@L 0` fails after N2 tries as TheFirmware.
/// * On a radio channel ([`AirTime`](crate::AirTime)) T2 is at least the air time of the next
///   frame of a burst (as long as the longer of the last two, 1.25 x + 50 ms, at most 5 s),
///   so that the acknowledgement does not follow every frame (FlexNet: one frame time at the
///   channel's baud rate). An unknown speed is measured from I frames of a burst with nothing
///   sent in between; until then T2 is 2.2 s.
/// * On a radio channel T1 and the round trip measurement start once what has been handed to
///   the device can have gone out, estimated from the air time of its bytes (TheFirmware
///   starts T1 when layer 1 has sent the frame, FlexNet stops T1 while its transmitter is
///   keyed; a KISS TNC reports neither). An unknown speed counts as 1200 bit/s until it has
///   been measured from received bursts or bounded by own bursts acknowledged whole; the
///   round trip measurement leaves out only the air time at a known or measured speed. Two
///   frames handed over at one time give no air time sample.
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
/// * In own busy at most 64 received I frames are kept; further ones are not acknowledged and
///   answered with RNR.
/// * Own busy is announced with an RNR after T2 also when no acknowledgement is due, and a REJ
///   or RNR waiting for T2 goes out before I frames instead of being replaced by their N(R)
///   (AX.25 2.2, 6.4.4.1 and 6.4.10); a poll with RR while a REJ waits is a REJ command with
///   poll.
/// * When own busy ends while a poll is outstanding, an RR response clears it instead of a
///   second poll (AX.25 2.2, 4.2.1). The RR poll when own busy ends otherwise waits for its
///   final before I frames go out.
/// * [`send_data`](Engine::send_data) refuses data once the DISC has been sent.
/// * A link reset drops the data waiting to be sent only when I frames are outstanding; with all
///   acknowledged it goes out on the link set up again (AX.25 2.2; TheFirmware drops it always).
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

    /// Sends a frame built by `link_frame` or `reply_frame`; kind and sequence numbers follow
    /// from the control field.
    fn emit(&mut self, f: Frame) {
        let g = finish(f);
        if self.gated() {
            self.held.push((g.encode(), g));
        } else {
            self.put(g);
        }
    }

    /// Sends a frame of the link; while the port is held it waits as the link's pending frame
    /// (a newer one replaces it). False: it waits.
    fn emit_link(&mut self, l: &mut Link, f: Frame) -> bool {
        let mut g = finish(f);
        // a newer RR (a poll after T1, say) still asks for the frame a REJ waiting asks for,
        // as long as nothing has come in sequence since: it replaces it as a REJ
        if g.kind == FrameKind::RR
            && l.pending_ctl.as_ref().is_some_and(|p| p.kind == FrameKind::REJ && p.nr == l.vr)
        {
            g = finish(Frame { ctl: (g.ctl & 0xF0) | CTL_REJ, ..g });
        }
        if self.gated() {
            l.pending_ctl = Some(g);
            return false;
        }
        // an S frame waiting is out of date: this one carries the newer N(R)
        if l.pending_ctl.as_ref().is_some_and(|p| is_s(p.kind)) {
            l.pending_ctl = None;
        }
        self.put(g);
        true
    }

    fn put(&mut self, g: Frame) {
        let raw = g.encode();
        self.put_raw(raw, g);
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

    /// DAMA: the port is held by a master and has not been released by its poll.
    fn gated(&self) -> bool {
        !self.released && self.now < self.dama_until
    }

    /// DAMA: frames of the link from the other station mark it as a slave link or not (any
    /// frame type, FlexNet); a command with poll on a slave link releases the port.
    fn dama_rx(&mut self, l: &mut Link) {
        l.dama = self.rx.dama;
        if l.dama {
            self.dama_until = self.now + DAMA_HOLD;
            l.dama_t = DAMA_T1;
            if self.rx.cmd && self.rx.pf {
                self.released = true;
            }
        }
    }

    fn link_frame(l: &Link, cmd: bool, pf: bool, ctl: u8) -> Frame {
        Frame {
            dest: l.peer.clone(),
            src: l.my.clone(),
            via: l.via.iter().map(|d| Digi { call: d.call.clone(), repeated: false }).collect(),
            v2: true,
            cmd,
            pf,
            ctl: if pf { ctl | CTL_PF } else { ctl },
            ..Frame::default()
        }
    }

    /// An I frame (`format` 0, N(S) `ns`) or S frame (`format` RR, RNR, REJ, SREJ) of the link
    /// with N(R) = V(R); on a modulo 128 link the numbers stand beside the control field.
    fn numbered(l: &Link, cmd: bool, pf: bool, format: u8, ns: u8) -> Frame {
        let ctl = if l.ext { format } else { (l.vr << 5) | (ns << 1) | format };
        Frame { ext: l.ext, nr: l.vr, ns, ..Core::link_frame(l, cmd, pf, ctl) }
    }

    /// An S frame of the link as the response to the frame being processed (see
    /// `reply_frame`).
    fn s_reply(&self, l: &Link, s_type: u8) -> Frame {
        let ctl = if l.ext { s_type } else { (l.vr << 5) | s_type };
        Frame { ext: l.ext, nr: l.vr, ..self.reply_frame(Some(l), ctl) }
    }

    /// A response to the frame being processed: back on its path, final = its poll. Without a
    /// received frame: to the station of the link, without final.
    fn reply_frame(&self, l: Option<&Link>, ctl: u8) -> Frame {
        match l {
            Some(l) if !self.in_rx => Core::link_frame(l, false, false, ctl),
            _ => Frame {
                dest: self.rx.src.clone(),
                src: self.rx.dest.clone(),
                via: reverse_path(&self.rx.via),
                v2: self.rx.v2,
                cmd: false,
                pf: self.rx.pf,
                ctl: if self.rx.pf { ctl | CTL_PF } else { ctl },
                ..Frame::default()
            },
        }
    }

    /// Also called when a frame is sent: T1 starts then, on a radio channel once what has
    /// been handed to the device can have been sent.
    fn set_t1(&self, l: &mut Link) {
        l.t1 = l.it1 + self.send_left();
        l.t3 = 0;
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
        l.t1 = 0;
        l.tries = 0;
        l.outage = 0;
        self.set_t3(l);
    }

    fn set_t2(&self, l: &mut Link, rs_type: u8) {
        l.rs_type = rs_type;
        // a DAMA slave acknowledges only in the answer to the master's poll
        l.t2 = if l.dama { 0 } else { self.params.t2.max(self.auto_t2(l)) };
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
        let whole = b.frames == acked as usize && l.flags & (LF_DIRTY | LF_MAXF1) == 0;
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
            && self.rx.ns == (p.ns + 1) & l.m()
            && self.sent == p.sent
        {
            let gap = self.now - p.at;
            let us = gap * 1000 / (bytes + HDLC_EXTRA) as u64;
            if gap <= AIR_GAP_MAX && (AIR_US_MIN..=AIR_US_MAX as u64).contains(&us) {
                self.air[self.air_n % AIR_SAMPLES] = us as u32;
                self.air_n += 1;
            }
        }
        l.last_i = Some(LastI { at: self.now, ns: self.rx.ns, sent: self.sent });
        l.prev_bytes = l.rx_bytes;
        l.rx_bytes = bytes;
    }

    fn clr_t2(&self, l: &mut Link) {
        l.rs_type = 0;
        l.t2 = 0;
    }

    /// Sends the response waiting for T2 now (RNR in own busy), without final.
    fn flush_t2(&mut self, l: &mut Link) {
        let t = if l.flags & LF_BUSY != 0 { CTL_RNR } else { l.rs_type };
        l.ltxd_nr = l.vr;
        let f = Core::numbered(l, false, false, t, 0);
        self.emit_link(l, f);
        self.clr_t2(l);
    }

    /// Before an I frame goes out: its N(R) acknowledges as an RR would, but a waiting REJ or
    /// an RNR of own busy would be lost with it (AX.25 2.2, 6.4.4.1 and 6.4.10); they go
    /// first.
    fn flush_t2_before_i(&mut self, l: &mut Link) {
        if l.rs_type != 0 && (l.rs_type != CTL_RR || l.flags & LF_BUSY != 0) {
            self.flush_t2(l);
        }
    }

    fn set_t3(&self, l: &mut Link) {
        l.t3 = self.params.t3;
    }

    fn set_isrtt(&self, l: &mut Link) {
        l.srtt = (l.via.len() as u32 + 1) * l.irtt;
        l.it1 = A3 * l.srtt;
        l.rtt = 0;
    }

    fn clr_rtt(&self, l: &mut Link) {
        if l.rtt != 0 && !l.dama {
            if l.flags & LF_DIRTY == 0 {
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
        l.flags &= !LF_DIRTY;
    }

    fn res_lnk(&self, l: &mut Link) {
        l.vs = 0;
        l.rtt = 0;
        l.vr = 0;
        l.ltxd_nr = 0;
        l.va = 0;
        l.flags = 0;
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
        l.t3 = 0;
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
        let keep = l.flags & (LF_BUSY | LF_DSLE);
        if l.vs != l.va {
            l.send_list.clear();
        }
        self.res_lnk(l);
        l.flags |= keep;
    }

    fn mclrlk(&mut self, l: &mut Link) {
        self.event_reason(l, Reason::Normal);
        self.clr_lnk(l);
    }

    /// Ends the link; a DISC held while the port is held stays and goes out when the port is
    /// released, after the link has gone (see [`Engine::purge`]).
    fn end_keeping_disc(&mut self, l: &mut Link, reason: Reason) {
        let disc = l.pending_ctl.take().filter(|f| f.kind == FrameKind::DISC);
        self.event_reason(l, reason);
        self.clr_lnk(l);
        l.pending_ctl = disc;
        l.state = State::Disconnected;
    }

    fn disc(&mut self, l: &mut Link) {
        self.res_lnk(l);
        self.send_command_u(l, CTL_DISC);
        l.state = State::DisconnectRequest;
    }

    fn send_s(&mut self, l: &mut Link, s_type: u8, command: bool) {
        // a DAMA slave does not poll: the master's poll asks for its state
        if command && l.dama {
            return;
        }
        // The answer to a poll stands for any waiting response (the poller repeats from its
        // N(R)). A poll of our own would lose a waiting REJ: the poll is the REJ command (AX.25
        // 2.2, 4.3.2.3), one frame, which also survives a port held under DAMA, where a link
        // keeps only its latest frame. An RNR poll tells own busy itself.
        let s_type =
            if command && s_type == CTL_RR && l.rs_type == CTL_REJ { CTL_REJ } else { s_type };
        self.clr_t2(l);
        l.ltxd_nr = l.vr;
        if command {
            let f = Core::numbered(l, true, true, s_type, 0);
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
            l.t1 = 0;
            l.t3 = 0;
        }
    }

    fn send_reply_u(&mut self, l: Option<&mut Link>, ctl: u8) {
        let f = self.reply_frame(l.as_deref(), ctl);
        match l {
            Some(l) => {
                self.emit_link(l, f);
            }
            None => self.emit(f),
        }
    }

    /// SABM or DISC; without poll on a DAMA slave link or while the port is held (FlexNet).
    fn send_command_u(&mut self, l: &mut Link, ctl: u8) {
        let poll = !(l.dama || self.now < self.dama_until);
        l.u_poll = poll;
        let f = Core::link_frame(l, true, poll, ctl);
        let sent = self.emit_link(l, f);
        self.t1_for(l, sent);
    }

    fn send_frmr(&mut self, l: &mut Link) {
        let mut f = self.reply_frame(Some(l), CTL_FRMR);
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
            l.frmr[0] = self.rx.ctl;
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

    /// Sends up to `max` I frames from the start of the send list (V(S) = V(A)).
    fn sdi(&mut self, l: &mut Link, max: usize) {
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
            let mut f = Core::numbered(l, true, false, 0, ns);
            f.pid = PID_TEXT;
            f.info = l.send_list[n].clone();
            l.count_sent(n);
            if n == 0 {
                l.burst = Some(Burst { at: self.now, bytes: 0, frames: 0 });
            }
            if let Some(b) = &mut l.burst {
                b.bytes += f.info.len() + 17 + 7 * f.via.len() + HDLC_EXTRA;
                b.frames += 1;
            }
            self.emit(f);
            if last {
                self.set_t1(l);
                // a DAMA slave sends when polled and its timers rest: no round trip to measure
                if l.rtt == 0 && !l.dama {
                    l.rtt = 1;
                    l.rtt_skip = self.send_left_low();
                }
            }
            self.clr_t2(l);
            l.t3 = 0;
            n += 1;
        }
    }

    /// After REJ: the first unacknowledged frame again, then one at a time.
    fn sdoi(&mut self, l: &mut Link) {
        l.rtt = 0;
        if l.vs != l.va {
            l.flags |= LF_MAXF1;
            l.old_vs = l.vs;
            l.vs = l.va;
            self.sdi(l, 1);
            l.vs = l.old_vs;
        }
    }

    /// T1 expired: a short first I frame with poll instead of RR, if there is one.
    fn sdi_poll(&mut self, l: &mut Link) {
        let short =
            !self.gated() && l.send_list.front().is_some_and(|d| d.len() < self.params.ipoll);
        if short && l.tries < 3 {
            self.flush_t2_before_i(l);
            l.ltxd_nr = l.vr;
            let mut f = Core::numbered(l, true, true, 0, l.va);
            f.pid = PID_TEXT;
            f.info = l.send_list[0].clone();
            l.count_sent(0);
            self.emit(f);
            // with nothing outstanding the frame is new: V(S) covers it, so that the final
            // can acknowledge it
            if l.vs == l.va {
                l.vs = (l.va + 1) & l.m();
            }
            self.set_t1(l);
            self.clr_t2(l);
            l.t3 = 0;
        } else {
            self.send_s(l, CTL_RR, true);
        }
    }

    /// Takes over the N(R) of the frame being processed. False: invalid, FRMR sent.
    fn srxd_nr(&mut self, l: &mut Link) -> bool {
        if l.state < State::InfoTransfer {
            return true;
        }
        let outstd = l.vs.wrapping_sub(l.va) & l.m();
        let mut new_ok = self.rx.nr.wrapping_sub(l.va) & l.m();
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
                l.va = self.rx.nr;
                self.clr_t1(l);
                let max = self.k_max(l);
                l.k = match self.params.window {
                    Window::Fixed => l.k,
                    _ if new_ok == outstd => (l.k + 1).min(max),
                    Window::Grow => l.k,
                    Window::Adapt => (new_ok as u32 + 1).min(max),
                };
                if new_ok != outstd {
                    if l.flags & LF_MAXF1 != 0 {
                        l.vs = self.rx.nr;
                    } else {
                        self.set_t1(l);
                    }
                } else {
                    l.flags &= !LF_MAXF1;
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
        if self.rx.pf && (!self.rx.cmd || master_poll) {
            self.clr_t1(l);
            l.rtt = 0;
            l.flags &= !LF_DIRTY;
            l.vs = l.va;
        } else if l.is_wait_ack() && l.t1 == 0 && l.pending_ctl.is_none() {
            // a poll held under DAMA starts T1 when it goes out
            self.set_t1(l);
        }
        true
    }

    fn is_nxt_i(&mut self, l: &mut Link) -> NextI {
        if l.state < State::InfoTransfer {
            return NextI::Take;
        }
        let ns = self.rx.ns;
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
        // was taken with this N(S) before (FlexNet checks the same).
        let old = ahead + lag > l.m() as u32 - 1
            || l.took[ns as usize] == fingerprint(&self.rx.info, self.rx.pid);
        // An old frame sent again (our acknowledgement was lost) is acknowledged with an RR (RNR
        // in own busy), not a REJ, which would have the frames sent since repeated as well (as
        // HamTerm does). It leaves the state as it is, and an answer already waiting for T2 (a
        // REJ, say) stays. A gap gets the REJ.
        let st = l.state as usize;
        match (old, self.rx.pf) {
            (true, true) => self.do_action(l, POLL_ACTS[st]),
            (true, false) if l.rs_type == 0 => self.do_action(l, STBL01A[st]),
            (true, false) => {}
            (false, true) => self.stma(l, &STB26B_A, &STBL26S),
            (false, false) => self.stma(l, &STBL26A, &STBL26S),
        }
        if old {
            return NextI::Discard;
        }
        NextI::Collect
    }

    fn deliver(&mut self, l: &mut Link, all: bool) {
        while all || l.host_room > 0 {
            let Some(d) = l.rcvd_list.pop_front() else { break };
            self.new_event(EventKind::Data(d), Some(l));
            l.host_room -= 1;
        }
    }

    fn stma(&mut self, l: &mut Link, acts: &Row, states: &Row) {
        self.do_action(l, acts[l.state as usize]);
        l.state = STATES[states[l.state as usize] as usize];
    }

    fn do_action(&mut self, l: &mut Link, a: u8) {
        match a {
            // a DISC held for the master's poll answers the poll itself: a DM before it would
            // tell the master that the link has gone already
            A_DM if l.pending_ctl.as_ref().is_some_and(|p| p.kind == FrameKind::DISC) => {}
            A_DM => self.send_reply_u(Some(l), CTL_DM),
            A_UA => self.send_reply_u(Some(l), CTL_UA),
            A_FRMR => self.send_frmr(l),
            A_RRR => self.send_s(l, CTL_RR, false),
            A_RNRR => self.send_s(l, CTL_RNR, false),
            A_REJR => self.send_s(l, CTL_REJ, false),
            A_T2RR => self.set_t2(l, CTL_RR),
            A_T2RNR => self.set_t2(l, CTL_RNR),
            A_T2REJ => self.set_t2(l, CTL_REJ),
            A_RRC => self.send_s(l, CTL_RR, true),
            A_RNRC => self.send_s(l, CTL_RNR, true),
            A_SABM => {
                // An own SABME not answered twice: SABM, which a station before AX.25 2.2 that
                // ignores SABME answers.
                if l.ext && l.state == State::LinkSetup && l.tries >= 2 && !l.resetting {
                    self.set_modulo(l, false);
                }
                self.send_command_u(l, if l.ext { CTL_SABME } else { CTL_SABM })
            }
            A_DISC => self.send_command_u(l, CTL_DISC),
            A_IPOLL => self.sdi_poll(l),
            _ => {}
        }
    }

    /// True: the frame still has to be repeated by a digipeater and is not for us; repeats it
    /// if we are the next digipeater.
    fn digipeat(&mut self, raw: &[u8], f: &Frame) -> bool {
        let Some(idx) = f.via.iter().position(|d| !d.repeated) else { return false };
        if self.params.digipeat && self.is_own(&f.via[idx].call) {
            let mut s = raw.to_vec();
            s[20 + 7 * idx] |= 0x80;
            let mut g = f.clone();
            g.via[idx].repeated = true;
            if self.gated() && !self.digi_released(f) {
                self.held.push((s, g));
            } else {
                self.put_raw(s, g);
                self.digi_answer_window(f);
            }
        }
        true
    }

    /// DAMA, a frame to repeat on a held port: true if it goes out at once. A frame of the
    /// master goes in the transmission the master has given it (as DB2OS made TheFirmware
    /// do in 1991; DG2FEF took it back); a station the master has polled through us answers
    /// it at once (see `digi_answer_window`). Anything else waits for the release.
    fn digi_released(&self, f: &Frame) -> bool {
        f.dama || self.answers_master(f)
    }

    /// The frame belongs to the answer of a station the master has polled through us.
    fn answers_master(&self, f: &Frame) -> bool {
        self.digi_answer.as_ref().is_some_and(|(station, master, until)| {
            self.now <= *until && f.src == *station && f.dest == *master
        })
    }

    /// DAMA, after repeating a frame: a poll of the master opens the window for the answer of
    /// the station polled, from when the repeated poll can have gone out; each frame of the
    /// answer keeps it open.
    fn digi_answer_window(&mut self, f: &Frame) {
        let until = self.now.max(self.on_air_until) + DAMA_DIGI_ANSWER;
        if f.dama && f.cmd && f.pf {
            self.digi_answer = Some((f.dest.clone(), f.src.clone(), until));
        } else if self.answers_master(f)
            && let Some(w) = &mut self.digi_answer
        {
            w.2 = until;
        }
    }

    fn receive(&mut self, l: &mut Link) {
        self.dama_rx(l);
        if l.t3 != 0 {
            self.set_t3(l);
        }
        let st = l.state;
        let kind = self.rx.kind;
        if st >= State::InfoTransfer
            && matches!(
                kind,
                FrameKind::I | FrameKind::RR | FrameKind::RNR | FrameKind::REJ | FrameKind::SREJ
            )
        {
            l.flags |= LF_PEERUP;
        }

        match kind {
            FrameKind::UI => {
                // a poll is answered as any poll: on a link in information transfer RR or RNR
                // with final (a DM would end the link at the other station), in the frame
                // reject state the FRMR again
                if self.rx.pf && self.rx.cmd {
                    self.do_action(l, POLL_ACTS[st as usize]);
                }
            }

            FrameKind::I => {
                if !self.srxd_nr(l) {
                    return;
                }
                // the master's poll ends waiting for the final, as with an S frame
                if self.rx.pf && l.dama && l.is_wait_ack() {
                    self.stma(l, &NO_ACTS, &STBL10S);
                }
                if st >= State::InfoTransfer {
                    self.measure_air(l);
                }
                // The host takes nothing and the other station ignores our RNR: nothing more
                // is kept. V(R) stays, so the frame is not acknowledged and comes again after
                // the busy state; the answer is RNR (TheFirmware has no such limit).
                if st >= State::InfoTransfer && l.rcvd_list.len() >= RCVD_MAX {
                    if l.flags & LF_BUSY == 0 {
                        l.flags |= LF_BUSY;
                        self.stma(l, &NO_ACTS, &STBL21S);
                    }
                    if self.rx.pf {
                        self.send_s(l, CTL_RNR, false);
                    } else {
                        self.set_t2(l, CTL_RNR);
                    }
                    return;
                }
                let next = self.is_nxt_i(l);
                if next == NextI::Discard {
                    return;
                }
                if self.rx.info.len() > MAX_INFO {
                    self.sd_frmr(l, 0x04);
                    return;
                }
                if next == NextI::Collect {
                    l.coll[self.rx.ns as usize] = Some((self.rx.info.clone(), self.rx.pid));
                    return;
                }
                let keep = st >= State::InfoTransfer && l.flags & LF_DSLE == 0;
                if keep {
                    if matches!(self.rx.pid, PID_TEXT | PID_SEGMENT) {
                        l.flags |= LF_FIRCVD;
                    }
                    take_data(l, self.rx.info.clone(), self.rx.pid);
                }
                if st >= State::InfoTransfer {
                    let ns = self.rx.ns as usize;
                    l.took[ns] = fingerprint(&self.rx.info, self.rx.pid);
                    l.coll[ns] = None;
                    // V(R) moves past the collected frames that follow without a gap, whatever
                    // their PID; only text goes to the host
                    while let Some((d, pid)) = l.coll[l.vr as usize].take() {
                        l.took[l.vr as usize] = fingerprint(&d, pid);
                        if keep {
                            take_data(l, d, pid);
                        }
                        l.vr = (l.vr + 1) & l.m();
                    }
                }
                if self.rx.pf {
                    self.stma(l, &POLL_ACTS, &STBL00S);
                } else {
                    self.stma(l, &STBL01A, &STBL00S);
                }
            }

            FrameKind::SREJ if self.params.ax25_version() != Version::V20 => {
                self.receive_srej(l, st)
            }

            FrameKind::RR | FrameKind::RNR | FrameKind::REJ | FrameKind::SREJ => {
                if !self.srxd_nr(l) {
                    return;
                }
                if !self.rx.info.is_empty() {
                    self.sd_frmr(l, 0x03);
                    return;
                }
                let (cmd, pf) = (self.rx.cmd, self.rx.pf);
                match kind {
                    FrameKind::RR | FrameKind::REJ => {
                        if cmd && pf && l.dama && l.is_wait_ack() {
                            self.stma(l, &NO_ACTS, &STBL10S);
                        }
                        match (cmd, pf) {
                            (true, true) => self.stma(l, &POLL_ACTS, &STBL02S),
                            (false, true) => self.stma(l, &NO_ACTS, &STBL10S),
                            _ => self.stma(l, &NO_ACTS, &STBL02S),
                        }
                        if kind == FrameKind::REJ && st >= State::InfoTransfer {
                            l.rejects = l.rejects.wrapping_add(1);
                            self.sdoi(l);
                        }
                    }
                    FrameKind::RNR => match (cmd, pf) {
                        (true, true) => {
                            if l.dama && l.is_wait_ack() {
                                self.stma(l, &NO_ACTS, &STBL14S);
                            }
                            self.stma(l, &POLL_ACTS, &STBL06S)
                        }
                        (false, true) => self.stma(l, &NO_ACTS, &STBL14S),
                        _ => self.stma(l, &NO_ACTS, &STBL06S),
                    },
                    _ => self.sd_frmr(l, 0x01),
                }
            }

            FrameKind::FRMR => {
                // our SABME: a station before AX.25 2.2, SABM follows (awaiting v2.2 connection)
                if st == State::LinkSetup && l.ext && !l.resetting {
                    self.fall_back(l);
                    return;
                }
                // our XID: a station before 2.2, whose parameters are those of 2.0 (6.3.2)
                if l.xid_sent && self.rx.info.first().is_some_and(|&c| c & !CTL_PF == CTL_XID) {
                    l.xid_sent = false;
                    return;
                }
                if st >= State::InfoTransfer || st == State::FrameReject {
                    for (i, b) in l.frmr.iter_mut().enumerate() {
                        *b = self.rx.info.get(i).copied().unwrap_or(0);
                    }
                    self.new_event(EventKind::FrameReject { remote: true, frmr: l.frmr }, Some(l));
                }
                self.clr_t2(l);
                self.stma(l, &STBL18A, &STBL18S);
            }

            FrameKind::TEST => {
                // answered in any state, with the information field if it fits (AX.25 2.2,
                // 4.3.3.8); a response tells nothing (the engine sends no TEST)
                if self.rx.cmd {
                    let mut f = self.reply_frame(Some(l), CTL_TEST);
                    if self.rx.info.len() <= MAX_INFO {
                        f.info = self.rx.info.clone();
                    }
                    self.emit(f);
                }
            }

            FrameKind::XID => self.receive_xid(l, st),

            _ => {
                if self.rx.info.is_empty() {
                    self.receive_u(l, st);
                } else {
                    self.sd_frmr(l, 0x03);
                }
            }
        }
    }

    /// XID (AX.25 2.2, 4.3.3.7 and 6.3.2): the command is answered in any state with the own
    /// parameters, and those of the other station apply to the link (its window and I field
    /// length, the greater N2); the response to our XID does the same.
    ///
    /// With `@V 0` the engine answers as a station before AX.25 2.2: the command gets an FRMR,
    /// and the other station then works with the parameters of 2.0. The link stays as it is:
    /// in the frame reject state it would wait for the other station to set it up again.
    /// Without a link a poll gets a DM, as any command.
    fn receive_xid(&mut self, l: &mut Link, st: State) {
        let v20 = self.params.ax25_version() == Version::V20;
        if !self.rx.cmd {
            if l.xid_sent && !v20 {
                l.xid_sent = false;
                self.apply_xid(l);
            }
            return;
        }
        if !v20 {
            // without a link the other station may ask for modulo 128 before its SABME
            let ext = match self.apply_xid(l) {
                Some(ext) if st == State::Disconnected => ext,
                _ => l.ext,
            };
            let mut f = self.reply_frame(Some(l), CTL_XID);
            f.info = self.xid_info(l, ext);
            self.emit(f);
            return;
        }
        if st >= State::InfoTransfer {
            let mut f = self.reply_frame(Some(l), CTL_FRMR);
            f.info = vec![self.rx.ctl, (l.vr << 5) | (l.vs << 1), 0x01];
            self.emit(f);
        } else if self.rx.pf {
            self.do_action(l, POLL_ACTS[st as usize]);
        }
    }

    /// The parameters of an XID frame being processed (FI 0x82, GI 0x80): the other station's
    /// window (PI 8) and I field length (PI 6) limit what we send, the greater N2 (PI 10)
    /// applies; T1 stays our own (it follows the round trip). Returns whether the station asks
    /// for modulo 128 (PI 3, bit 11); None if the frame has no parameters.
    fn apply_xid(&self, l: &mut Link) -> Option<bool> {
        let d = &self.rx.info;
        if d.len() < 4 || d[0] != 0x82 || d[1] != 0x80 {
            return None;
        }
        let end = (4 + u16::from_be_bytes([d[2], d[3]]) as usize).min(d.len());
        let mut ext = l.ext;
        let mut p = 4;
        while p + 2 <= end {
            let (pi, pl) = (d[p], d[p + 1] as usize);
            let Some(pv) = d.get(p + 2..p + 2 + pl) else { break };
            let v = pv.iter().take(4).fold(0u32, |v, &b| (v << 8) | b as u32);
            match pi {
                3 if pv.len() >= 2 => ext = pv[1] & 0x08 != 0,
                6 if v >= 8 => l.peer_n1 = (v as usize / 8).min(MAX_INFO),
                8 if v >= 1 => l.peer_k = v.min(127),
                10 if l.n2 != 0 && v >= 1 => l.n2 = l.n2.max(v.min(255)),
                _ => {}
            }
            p += 2 + pl;
        }
        l.k = l.k.min(self.k_max(l));
        Some(ext)
    }

    /// The information field of an own XID (AX.25 2.2, 4.3.3.7): half duplex, implicit reject
    /// (REJ: the frame collector keeps what comes out of sequence), modulo 128 or 8, I field
    /// 256 octets, the window we take (any up to the modulus), T1 and N2.
    fn xid_info(&self, l: &Link, ext: bool) -> Vec<u8> {
        fn be(v: u32) -> Vec<u8> {
            let b = v.to_be_bytes();
            b[b.iter().position(|&x| x != 0).unwrap_or(3)..].to_vec()
        }
        let mut d = vec![0x82, 0x80, 0, 0];
        let mut put = |pi: u8, pv: &[u8]| {
            d.push(pi);
            d.push(pv.len() as u8);
            d.extend_from_slice(pv);
        };
        // balanced mode (bit 0), half duplex (bit 5)
        put(2, &[0x21, 0x00]);
        // REJ (bit 1), modulo 8 (bit 10) or 128 (bit 11), and bits 7, 13, 15, 17
        put(3, &[0x82, if ext { 0xA8 } else { 0xA4 }, 0x02]);
        put(6, &be(MAX_INFO as u32 * 8));
        put(8, &[if ext { 127 } else { 7 }]);
        put(9, &be(l.it1.max(1)));
        put(10, &be(if l.n2 == 0 { 255 } else { l.n2.min(255) }));
        let gl = (d.len() - 4) as u16;
        d[2..4].copy_from_slice(&gl.to_be_bytes());
        d
    }

    /// SREJ (AX.25 2.2, 4.3.2.4 and 6.4.8): the I frame N(R) goes again; with P/F set N(R)
    /// acknowledges as in an RR, without it acknowledges nothing (a frame not outstanding, as
    /// after a repeated SREJ, goes not again). The other station is not busy, as after an RR.
    fn receive_srej(&mut self, l: &mut Link, st: State) {
        l.rejects = l.rejects.wrapping_add(1);
        let nr = self.rx.nr;
        if self.rx.pf && !self.srxd_nr(l) {
            return;
        }
        if !self.rx.info.is_empty() {
            self.sd_frmr(l, 0x03);
            return;
        }
        match (self.rx.cmd, self.rx.pf) {
            (true, true) => self.stma(l, &POLL_ACTS, &STBL02S),
            (false, true) => self.stma(l, &NO_ACTS, &STBL10S),
            _ => self.stma(l, &NO_ACTS, &STBL02S),
        }
        // after the final V(S) is back at V(A): everything outstanding goes again anyway
        if st >= State::InfoTransfer && l.vs != l.va {
            self.send_again(l, nr);
        }
    }

    /// The outstanding I frame `ns` once more (SREJ), without poll.
    fn send_again(&mut self, l: &mut Link, ns: u8) {
        let i = (ns.wrapping_sub(l.va) & l.m()) as usize;
        if self.gated() || i >= (l.vs.wrapping_sub(l.va) & l.m()) as usize {
            return;
        }
        let Some(d) = l.send_list.get(i).cloned() else { return };
        self.flush_t2_before_i(l);
        l.ltxd_nr = l.vr;
        let mut f = Core::numbered(l, true, false, 0, ns);
        f.pid = PID_TEXT;
        f.info = d;
        l.count_sent(i);
        self.emit(f);
        // which copy an acknowledgement answers is not known: no round trip sample
        l.rtt = 0;
        if l.t1 == 0 {
            self.set_t1(l);
        }
        self.clr_t2(l);
        l.t3 = 0;
    }

    /// Our SABME has been refused (FRMR, DM) or not answered: SABM, as a station before 2.2
    /// expects it.
    fn fall_back(&mut self, l: &mut Link) {
        self.set_modulo(l, false);
        self.res_lnk(l);
        self.send_command_u(l, CTL_SABM);
    }

    /// The other station has answered our SABM(E) or sent its own at the same time: the link
    /// is up (CONNECTED, but not after an own reset of a 2.2 link, which has been reported).
    fn link_up(&mut self, l: &mut Link) {
        let resetting = std::mem::take(&mut l.resetting);
        // a reset keeps own busy and a disconnect asked for after the data (`reset_data`)
        let keep = if resetting { l.flags & (LF_BUSY | LF_DSLE) } else { 0 };
        self.res_lnk(l);
        l.flags |= keep;
        // the round trip of the path as at the connect (digipeaters)
        self.set_isrtt(l);
        if !resetting {
            self.new_event(EventKind::Connected, Some(l));
        }
    }

    /// AX.25 2.2 sends no FRMR: an error sets the link up again with SABME (C4.3, "establish
    /// data link"). The host sees a link reset.
    fn reset_link(&mut self, l: &mut Link) {
        self.reset_data(l);
        self.new_event(EventKind::LinkReset { remote: false }, Some(l));
        l.resetting = true;
        self.send_command_u(l, CTL_SABME);
        l.state = State::LinkSetup;
    }

    fn receive_u(&mut self, l: &mut Link, st: State) {
        let v20 = self.params.ax25_version() == Version::V20;
        match self.rx.kind {
            FrameKind::SABM | FrameKind::SABME if self.rx.kind == FrameKind::SABM || !v20 => {
                let ext = self.rx.kind == FrameKind::SABME;
                match st {
                    State::Disconnected => {
                        if self.rx.v2
                            && self.active_links < self.params.max_links
                            && self.is_own(&self.rx.dest)
                        {
                            // the host decides (accept, refuse)
                            self.set_modulo(l, ext);
                            l.handle = self.next_handle;
                            self.next_handle += 1;
                            l.pending = true;
                            l.pending_pf = self.rx.pf;
                            self.new_event(EventKind::Incoming, Some(l));
                        } else {
                            self.connect_request();
                            self.send_reply_u(Some(l), CTL_DM);
                        }
                        return;
                    }
                    State::LinkSetup => {
                        // both stations connect at the same time
                        if !same_path(&reverse_path(&self.rx.via), &l.via) || !self.rx.v2 {
                            self.event_reason(l, Reason::Busy);
                            self.clr_lnk(l);
                            self.send_reply_u(Some(l), CTL_DM);
                            l.state = State::Disconnected;
                            return;
                        }
                        // the modulo of the other station's SABM(E)
                        self.set_modulo(l, ext);
                        self.link_up(l);
                    }
                    State::DisconnectRequest => {
                        // Our DISC and its SABM cross: both stations end the link and answer
                        // with DM (AX.25 2.2, 6.3.6.2; TheFirmware answers with UA, after which
                        // the other station thinks it is connected)
                        self.mclrlk(l);
                        self.send_reply_u(Some(l), CTL_DM);
                        l.state = State::Disconnected;
                        return;
                    }
                    _ => {
                        // A SABM before the other station has sent anything on the link repeats
                        // the connect (the UA got lost): the link stays as it is.
                        if l.flags & (LF_FIRCVD | LF_PEERUP) != 0 || l.ext != ext {
                            self.reset_data(l);
                            self.set_modulo(l, ext);
                            l.via = reverse_path(&self.rx.via);
                            self.new_event(EventKind::LinkReset { remote: true }, Some(l));
                        }
                    }
                }
                self.stma(l, &STBL08A, &STBL08S);
            }

            FrameKind::DISC => {
                if st == State::Disconnected {
                    self.send_reply_u(Some(l), CTL_DM);
                    return;
                }
                if st == State::LinkSetup {
                    self.event_reason(l, Reason::Busy);
                    self.clr_lnk(l);
                } else {
                    self.deliver(l, true);
                    self.mclrlk(l);
                }
                self.stma(l, &STBL09A, &ALL_ZERO);
            }

            FrameKind::UA => {
                if st < State::RejSent {
                    if st == State::LinkSetup {
                        let initial = !l.resetting;
                        self.link_up(l);
                        // the station that connects with SABME offers its parameters (AX.25
                        // 2.2, C4.3)
                        if initial && l.ext {
                            let mut f = Core::link_frame(l, true, true, CTL_XID);
                            f.info = self.xid_info(l, true);
                            l.xid_sent = true;
                            self.emit(f);
                        }
                    } else if st == State::DisconnectRequest {
                        self.mclrlk(l);
                    }
                } else {
                    self.reset_data(l);
                    self.new_event(EventKind::LinkReset { remote: false }, Some(l));
                }
                self.stma(l, &STBL16A, &STBL16S);
            }

            FrameKind::DM => {
                // After a SABM with poll only a DM with final refuses the connect; one without
                // is unsolicited, sent before the SABM came (AX.25 2.2, 6.3.6.3). A V1 station
                // sets no final.
                if st == State::LinkSetup && l.u_poll && self.rx.v2 && !self.rx.pf {
                    return;
                }
                // A DM to our SABME refuses AX.25 2.2 (6.3.1), a station before 2.2 may refuse
                // only the frame it does not know: SABM follows, whose DM ends the connect.
                if st == State::LinkSetup && l.ext && !l.resetting {
                    self.fall_back(l);
                    return;
                }
                if st != State::Disconnected {
                    if st == State::LinkSetup {
                        self.event_reason(l, Reason::Busy);
                        self.clr_lnk(l);
                    } else {
                        // what has been received (and acknowledged) still goes to the host
                        self.deliver(l, true);
                        self.mclrlk(l);
                    }
                }
                self.stma(l, &NO_ACTS, &ALL_ZERO);
            }

            FrameKind::SABME => {
                if st == State::Disconnected {
                    // AX.25 2.2 stations fall back to SABM after an FRMR
                    if self.rx.cmd && self.is_own(&self.rx.dest) {
                        l.frmr = [self.rx.ctl, 0, 0x01];
                        self.send_frmr(l);
                    }
                } else {
                    self.sd_frmr(l, 0x01);
                }
            }

            _ => self.sd_frmr(l, 0x01),
        }
    }

    fn connect_request(&mut self) {
        let path = self.rx.src.to_string();
        self.events.push(Event {
            handle: 0,
            my_call: String::new(),
            path,
            kind: EventKind::ConnectRequest,
        });
    }
}

// ---------------------------------------------------------------------------------------------
// Host side

impl Engine {
    pub fn new() -> Engine {
        Engine {
            links: Vec::new(),
            core: Core {
                params: Params::default(),
                own: Vec::new(),
                next_handle: 1,
                monitoring: false,
                outbox: Vec::new(),
                events: Vec::new(),
                rx: Frame::default(),
                in_rx: false,
                active_links: 0,
                rx_len: 0,
                now: 0,
                sent: 0,
                air: [0; AIR_SAMPLES],
                air_n: 0,
                dama_until: 0,
                on_air_until: 0,
                on_air_low: 0,
                own_air: 0,
                released: false,
                held: Vec::new(),
                digi_answer: None,
                max_info: MAX_INFO,
            },
            last_tick: None,
        }
    }

    /// Sets the parameters (clamped to valid values); links take them over when they start.
    pub fn set_params(&mut self, params: Params) {
        self.core.params = params.clamped();
    }

    pub fn params(&self) -> &Params {
        &self.core.params
    }

    /// Own calls with SSID ("DG1FAZ-3"): incoming connects, digipeater. Invalid ones are skipped.
    pub fn set_own_calls<S: AsRef<str>>(&mut self, calls: &[S]) {
        self.core.own = calls.iter().filter_map(|c| Callsign::parse(c.as_ref())).collect();
    }

    /// Monitor events for every received and sent frame.
    pub fn set_monitoring(&mut self, on: bool) {
        self.core.monitoring = on;
    }

    pub fn monitoring(&self) -> bool {
        self.core.monitoring
    }

    /// The longest information field the transport carries (a Linux interface with a small
    /// MTU): I and UI frames carry at most that many bytes, 1 to [`MAX_INFO`].
    pub fn set_max_info(&mut self, n: usize) {
        self.core.max_info = n.clamp(1, MAX_INFO);
    }

    /// A frame (without FCS) that another program sent on the channel of the port (a Linux
    /// interface the kernel and other programs share): a monitor event when monitoring, and
    /// nothing else; layer 2 does not take it as received.
    pub fn monitor_sent(&mut self, raw: &[u8]) {
        if self.core.monitoring
            && let Some(f) = Frame::decode(raw)
        {
            self.core.event_monitor(f, true);
        }
    }

    fn link_index(&self, handle: u32) -> Option<usize> {
        self.links.iter().position(|l| l.handle == handle)
    }

    fn find_link(&self, my: &Callsign, peer: &Callsign) -> Option<usize> {
        self.links.iter().position(|l| l.my == *my && l.peer == *peer)
    }

    /// Removes the links that have ended. A frame one of them still has to send (held while the
    /// port is held: a UA to a DISC, a DM, its own DISC) waits with the frames without a link.
    fn purge(&mut self) {
        let held = &mut self.core.held;
        self.links.retain_mut(|l| {
            let keep = l.state != State::Disconnected || l.pending;
            if !keep && let Some(f) = l.pending_ctl.take() {
                held.push((f.encode(), f));
            }
            keep
        });
    }

    /// C: sets up a link from `my_call` to `path` ("CALL DIGI DIGI"); returns its handle.
    pub fn connect(&mut self, my_call: &str, path: &str) -> Result<u32, ConnectError> {
        let my = Callsign::parse(my_call).ok_or(ConnectError::BadCall)?;
        let (peer, via) = parse_path(path).ok_or(ConnectError::BadCall)?;
        if my == peer {
            return Err(ConnectError::BadCall);
        }
        if self.find_link(&my, &peer).is_some() {
            return Err(ConnectError::Exists);
        }
        let c = &mut self.core;
        let mut l = Link::new(my, peer, via);
        c.init_link(&mut l);
        if c.params.ax25_version() == Version::Connect {
            c.set_modulo(&mut l, true);
        }
        c.set_isrtt(&mut l);
        l.handle = c.next_handle;
        c.next_handle += 1;
        let sabm = if l.ext { CTL_SABME } else { CTL_SABM };
        c.send_command_u(&mut l, sabm);
        l.state = State::LinkSetup;
        let h = l.handle;
        self.links.push(l);
        Ok(h)
    }

    /// Whether a link between the two calls exists.
    pub fn link_exists(&self, my_call: &str, call: &str) -> bool {
        match (Callsign::parse(my_call), Callsign::parse(call)) {
            (Some(my), Some(peer)) => self.find_link(&my, &peer).is_some(),
            _ => false,
        }
    }

    /// D: the first call ends the link after the data, the second (or `now`) at once.
    pub fn disconnect(&mut self, handle: u32, now: bool) {
        let Some(i) = self.link_index(handle) else { return };
        let (l, c) = (&mut self.links[i], &mut self.core);
        if l.pending {
            l.pending = false;
        } else {
            match l.state {
                State::Disconnected => {}
                State::LinkSetup => {
                    c.send_command_u(l, CTL_DISC);
                    c.end_keeping_disc(l, Reason::Normal);
                }
                State::DisconnectRequest => c.end_keeping_disc(l, Reason::Normal),
                _ => {
                    if l.flags & LF_DSLE != 0 || now {
                        c.disc(l);
                    } else {
                        l.flags |= LF_DSLE;
                        l.rcvd_list.clear();
                        if l.send_list.is_empty() {
                            c.disc(l);
                        }
                    }
                }
            }
        }
        self.purge();
    }

    /// Ends the link at once and without waiting for an answer.
    pub fn kill(&mut self, handle: u32) {
        let Some(i) = self.link_index(handle) else { return };
        let (l, c) = (&mut self.links[i], &mut self.core);
        if l.pending {
            l.pending = false;
        } else if l.state != State::Disconnected {
            if l.state != State::DisconnectRequest {
                c.send_command_u(l, CTL_DISC);
            }
            c.end_keeping_disc(l, Reason::Normal);
        }
        self.purge();
    }

    pub fn kill_all(&mut self) {
        let handles: Vec<u32> = self.links.iter().rev().map(|l| l.handle).collect();
        for h in handles {
            self.kill(h);
        }
    }

    /// Answers an incoming SABM with UA: the link is in information transfer.
    pub fn accept(&mut self, handle: u32) {
        let Some(i) = self.link_index(handle) else { return };
        let (l, c) = (&mut self.links[i], &mut self.core);
        if !l.pending {
            return;
        }
        l.pending = false;
        c.res_lnk(l);
        l.it1 = A3 * l.irtt;
        c.emit(Core::link_frame(l, false, l.pending_pf, CTL_UA));
        l.state = State::InfoTransfer;
    }

    /// Refuses an incoming SABM, with DM or silently.
    pub fn refuse(&mut self, handle: u32, send_dm: bool) {
        let Some(i) = self.link_index(handle) else { return };
        let (l, c) = (&mut self.links[i], &mut self.core);
        if !l.pending {
            return;
        }
        if send_dm {
            c.emit(Core::link_frame(l, false, l.pending_pf, CTL_DM));
        }
        l.pending = false;
        l.state = State::Disconnected;
        self.purge();
    }

    /// Queues data in I frames of [`MAX_INFO`] bytes (fewer if the other station asks so by
    /// XID, or the transport carries fewer: [`Self::set_max_info`]); `process` sends them. False if the link
    /// does not take data (none, pending, disconnected, being cleared: the data would vanish
    /// with the link).
    pub fn send_data(&mut self, handle: u32, data: &[u8]) -> bool {
        let Some(i) = self.link_index(handle) else { return false };
        let l = &mut self.links[i];
        if l.pending
            || matches!(l.state, State::Disconnected | State::DisconnectRequest)
            || l.flags & LF_DSLE != 0
        {
            return false;
        }
        // I fields as long as the other station takes (XID) and the transport carries, at
        // most 256 octets
        let n = l.peer_n1.min(self.core.max_info).clamp(1, MAX_INFO);
        l.send_list.extend(data.chunks(n).map(<[u8]>::to_vec));
        true
    }

    /// Frames the host still takes; without room the link goes into own busy.
    pub fn set_host_room(&mut self, handle: u32, room: i64) {
        if let Some(i) = self.link_index(handle) {
            self.links[i].host_room = room;
        }
    }

    /// Sends text as UI frames from `my_call` to `path`. False if a call is invalid.
    pub fn send_ui(&mut self, my_call: &str, path: &str, text: &[u8]) -> bool {
        let (Some(src), Some((dest, via))) = (Callsign::parse(my_call), parse_path(path)) else {
            return false;
        };
        let pf = self.core.params.ui_poll;
        let f = Frame {
            dest,
            src,
            via,
            v2: true,
            cmd: true,
            pf,
            ctl: if pf { CTL_UI | CTL_PF } else { CTL_UI },
            kind: FrameKind::UI,
            pid: PID_TEXT,
            ..Frame::default()
        };
        let mut chunks: Vec<&[u8]> = text.chunks(self.core.max_info).collect();
        if chunks.is_empty() {
            chunks.push(&[]);
        }
        for c in chunks {
            self.core.emit(Frame { info: c.to_vec(), ..f.clone() });
        }
        true
    }

    pub fn link_info(&self, handle: u32) -> Option<LinkInfo> {
        let l = &self.links[self.link_index(handle)?];
        Some(LinkInfo {
            state: l.state,
            tries: l.tries,
            unack: l.send_list.len(),
            t1: l.it1,
            max_frame: l.k,
            dama: l.dama,
            srtt: l.srtt,
            i_sent: l.i_sent,
            i_resent: l.i_resent,
            i_received: l.i_received,
            rejects: l.rejects,
        })
    }

    /// A link across a restart of the program: what the link shares with the other station as
    /// "Name=value" lines (calls, path, sequence numbers, I frames not yet acknowledged or not
    /// yet sent, received ones not yet passed to the host). Only a link in information
    /// transfer that is not being cleared.
    pub fn export_link(&self, handle: u32) -> Option<Vec<String>> {
        let l = &self.links[self.link_index(handle)?];
        if l.pending || l.state < State::InfoTransfer || l.flags & LF_DSLE != 0 {
            return None;
        }
        // After REJ (one frame at a time) V(S) may stand at the frame to be repeated; the other
        // station may hold the frames up to the old V(S).
        let mut vs = if l.flags & LF_MAXF1 != 0 { l.old_vs } else { l.vs };
        if (vs.wrapping_sub(l.va) & l.m()) as usize > l.send_list.len() {
            vs = (l.va + l.send_list.len() as u8) & l.m();
        }
        let mut v = vec![
            format!("My={}", l.my),
            format!("Path={}", l.path()),
            format!("VS={vs}"),
            format!("VR={}", l.vr),
            format!("VA={}", l.va),
            format!("Srtt={}", l.srtt),
        ];
        if l.ext {
            v.push("Mod=128".to_string());
        }
        v.extend(l.send_list.iter().map(|d| format!("S={}", hex(d))));
        v.extend(l.rcvd_list.iter().map(|d| format!("R={}", hex(d))));
        Some(v)
    }

    /// Sets up an exported link again under `handle` and asks the other station for its state
    /// at once (RR command with poll, as after T1). False: invalid values or the link exists.
    pub fn import_link<S: AsRef<str>>(&mut self, handle: u32, values: &[S]) -> bool {
        if handle == 0 || self.link_index(handle).is_some() {
            return false;
        }
        let value = |name: &str| -> &str {
            values
                .iter()
                .find_map(|s| {
                    let s = s.as_ref();
                    let (n, v) = s.split_once('=')?;
                    n.eq_ignore_ascii_case(name).then_some(v)
                })
                .unwrap_or("")
        };
        let Some(my) = Callsign::parse(value("My")) else { return false };
        let Some((peer, via)) = parse_path(value("Path")) else { return false };
        if my == peer || self.find_link(&my, &peer).is_some() {
            return false;
        }
        let ext = value("Mod") == "128";
        let m: u8 = if ext { 0x7F } else { 0x07 };
        let seq = |name: &str| {
            crate::frame::parse_int(value(name))
                .filter(|v| (0..=m as i64).contains(v))
                .map(|v| v as u8)
        };
        let (Some(vs), Some(vr), Some(va)) = (seq("VS"), seq("VR"), seq("VA")) else {
            return false;
        };
        let srtt = crate::frame::parse_int(value("Srtt")).unwrap_or(0);
        let mut l = Link::new(my, peer, via);
        for s in values {
            let s = s.as_ref();
            let Some((n, v)) = s.split_once('=') else { continue };
            if n == "S" || n == "R" {
                // an I frame without data is valid (and lands in the received list as well)
                let Some(d) = unhex(v) else { return false };
                if n == "S" { l.send_list.push_back(d) } else { l.rcvd_list.push_back(d) }
            }
        }
        if (vs.wrapping_sub(va) & m) as usize > l.send_list.len() {
            return false;
        }
        let c = &mut self.core;
        l.ext = ext;
        c.init_link(&mut l);
        c.set_isrtt(&mut l);
        if (RTT_MIN as i64..=RTT_MAX as i64).contains(&srtt) {
            l.srtt = srtt as u32;
            l.it1 = A3 * l.srtt;
        }
        l.vs = vs;
        l.vr = vr;
        l.va = va;
        l.ltxd_nr = vr;
        l.handle = handle;
        if handle >= c.next_handle {
            c.next_handle = handle + 1;
        }
        // Frames may have been lost while the program was not running: ask, as after T1. The
        // answer acknowledges what has arrived; the rest is sent again.
        l.state = State::WaitAck;
        l.flags |= LF_DIRTY | LF_PEERUP;
        c.send_s(&mut l, CTL_RR, true);
        self.links.push(l);
        true
    }

    /// Removes the link without a frame and without an event.
    pub fn forget(&mut self, handle: u32) {
        if let Some(i) = self.link_index(handle) {
            self.links.remove(i);
        }
    }

    /// A received frame without FCS.
    pub fn input(&mut self, raw: &[u8]) {
        let Some(mut f) = Frame::decode(raw) else { return };
        // I and S frames of a modulo 128 link have a control field of two bytes
        if is_numbered(f.ctl)
            && f.via.iter().all(|d| d.repeated)
            && self.links.iter().any(|l| l.ext && !l.pending && l.my == f.dest && l.peer == f.src)
        {
            let Some(g) = Frame::decode_mod(raw, true) else { return };
            f = g;
        }
        if self.core.monitoring {
            self.core.event_monitor(f.clone(), false);
        }
        // a call with other characters than A-Z and 0-9 (or blanks inside) is no station:
        // such a frame is only monitored
        if !(f.src.is_valid() && f.dest.is_valid() && f.via.iter().all(|d| d.call.is_valid())) {
            return;
        }
        if self.core.digipeat(raw, &f) {
            return;
        }
        let active = self.links.len();
        let c = &mut self.core;
        c.rx = f;
        c.rx_len = raw.len();
        c.in_rx = true;
        c.active_links = active;
        let (dest, src) = (c.rx.dest.clone(), c.rx.src.clone());
        if let Some(i) = self.links.iter().position(|l| l.my == dest && l.peer == src) {
            let l = &mut self.links[i];
            if !l.pending {
                c.receive(l);
            } else if c.rx.kind == FrameKind::DISC {
                // the other station gives up before the host has answered the connect: it gets
                // the DM (no UA has gone out), the host the end of the link
                l.pending = false;
                c.send_reply_u(Some(l), CTL_DM);
                c.event_reason(l, Reason::Normal);
            }
            // anything else for a pending link waits for accept or refuse
        } else if c.is_own(&dest) {
            // a free link block
            let mut t = Link::new(dest, src, reverse_path(&c.rx.via));
            c.init_link(&mut t);
            c.receive(&mut t);
            // an incoming connect waits for the host; an answer held while the port is held
            // waits without the link
            if t.pending {
                self.links.push(t);
            } else if let Some(f) = t.pending_ctl.take() {
                c.held.push((f.encode(), f));
            }
        } else if self.links.iter().any(|l| l.my == dest) && c.rx.pf && c.rx.cmd {
            c.send_reply_u(None, CTL_DM);
            if c.rx.kind == FrameKind::SABM {
                c.connect_request();
            }
        }
        self.core.in_rx = false;
        self.purge();
    }

    /// Lets `elapsed` ms pass (at most one hour at a time): runs the timers T1, T2, T3 and the
    /// round trip measurement.
    pub fn advance(&mut self, elapsed: u32) {
        let dt = elapsed.min(3_600_000);
        if dt == 0 {
            return;
        }
        let c = &mut self.core;
        c.now += dt as u64;
        // the port stays held as long as there is a slave link, before the timers of the
        // other links run: they must not send meanwhile
        let live = |l: &Link| !l.pending && l.state != State::Disconnected;
        if self.links.iter().any(|l| live(l) && l.slave() && l.dama_t > dt) {
            c.dama_until = c.now + DAMA_HOLD;
        }
        for l in self.links.iter_mut() {
            if !live(l) {
                continue;
            }

            if l.slave() {
                // T1, T2 and T3 rest while the master polls
                if l.dama_t > dt {
                    l.dama_t -= dt;
                    continue;
                }
                l.dama = false;
                l.t1 = dt;
                l.rs_type = 0;
            }

            if l.tries > 0 {
                l.outage = l.outage.saturating_add(dt);
            }

            if l.t1 != 0 {
                if l.t1 <= dt {
                    l.t1 = 0;
                    l.flags |= LF_DIRTY;
                    c.set_t3(l);
                    l.tries += 1;
                    // in information transfer a fade shorter than @L does not end the link
                    let holding = l.state >= State::InfoTransfer && l.outage < c.params.min_outage;
                    if l.n2 == 0 || l.tries < l.n2 || holding {
                        if l.n2 != 0 && l.tries >= l.n2 {
                            // past N2: poll less often, as FlexNet does
                            l.it1 = (l.it1 + l.it1 / 8 + 100).min(T1_HOLD_MAX.max(l.it1));
                        }
                        c.stma(l, &STBL23A, &STBL23S);
                    } else if l.state == State::DisconnectRequest {
                        // the DISC has gone N2 times without an answer: the link ends as asked,
                        // without another DISC (AX.25 2.2, awaiting release; TheFirmware and
                        // Delphi send one more and report a link failure)
                        l.tries = 0;
                        c.end_keeping_disc(l, Reason::Normal);
                        continue;
                    } else {
                        l.tries = 0;
                        // what has been received (and acknowledged) still goes to the host
                        c.deliver(l, true);
                        c.send_command_u(l, CTL_DISC);
                        c.end_keeping_disc(l, Reason::LinkFailure);
                        continue;
                    }
                } else {
                    l.t1 -= dt;
                }
            }

            if l.rtt != 0 {
                // with N2 = 0 a silent station keeps the measurement running without end
                l.rtt = l.rtt.saturating_add(dt);
            }

            if l.rs_type != 0 {
                if l.t2 <= dt {
                    c.flush_t2(l);
                } else {
                    l.t2 -= dt;
                }
            }

            if l.t3 != 0 {
                if l.t3 <= dt {
                    l.t3 = 0;
                    c.stma(l, &STBL24A, &STBL23S);
                } else {
                    l.t3 -= dt;
                }
            }
        }
        self.purge();
    }

    /// Advances to the monotonic time `now_ms`; the first call only sets the start.
    pub fn tick(&mut self, now_ms: u64) {
        if let Some(last) = self.last_tick {
            self.advance(now_ms.saturating_sub(last).min(u32::MAX as u64) as u32);
        }
        self.last_tick = Some(now_ms);
    }

    /// Sends I frames, passes received data to the host, handles own busy and the disconnect
    /// after the data.
    pub fn process(&mut self) {
        let c = &mut self.core;
        if !c.gated() {
            for l in self.links.iter_mut() {
                if let Some(mut f) = l.pending_ctl.take() {
                    if is_s(f.kind) {
                        // a REJ whose frame has come in sequence since is out of date
                        if f.kind == FrameKind::REJ && f.nr != l.vr {
                            f.ctl = (f.ctl & 0xF0) | CTL_RR;
                        }
                        // acknowledges what has come since
                        if f.ext {
                            f.nr = l.vr;
                        } else {
                            f.ctl = (l.vr << 5) | (f.ctl & 0x1f);
                        }
                        f = finish(f);
                        l.ltxd_nr = l.vr;
                    }
                    // a poll, SABM, DISC or FRMR held: T1 starts now that it goes out
                    let timed = f.cmd
                        && (f.pf
                            || matches!(
                                f.kind,
                                FrameKind::SABM | FrameKind::SABME | FrameKind::DISC
                            ))
                        || f.kind == FrameKind::FRMR;
                    c.put(f);
                    if timed {
                        c.set_t1(l);
                    }
                }
            }
            for (raw, f) in std::mem::take(&mut c.held) {
                c.put_raw(raw, f);
            }
        }
        for l in self.links.iter_mut() {
            if l.pending {
                continue;
            }
            let sending = matches!(
                l.state,
                State::InfoTransfer | State::RejSent | State::DeviceBusy | State::RejSentDeviceBusy
            );
            if sending && l.vs == l.va {
                if l.flags & LF_MAXF1 == 0 {
                    let k = l.k as usize;
                    c.sdi(l, k);
                } else {
                    c.sdi(l, 1);
                    l.vs = l.old_vs;
                }
            }
        }
        for l in self.links.iter_mut() {
            if l.pending || l.state == State::Disconnected {
                continue;
            }
            if l.flags & LF_DSLE != 0 && l.send_list.is_empty() {
                c.disc(l);
            } else {
                c.deliver(l, false);
                if l.flags & LF_BUSY == 0 {
                    if !l.rcvd_list.is_empty() {
                        l.flags |= LF_BUSY;
                        // RNR at the next opportunity (AX.25 2.2, 6.4.10); a response waiting
                        // for T2 becomes the RNR
                        if l.state >= State::InfoTransfer && l.rs_type == 0 {
                            c.set_t2(l, CTL_RNR);
                        }
                        c.stma(l, &NO_ACTS, &STBL21S);
                    }
                } else if l.rcvd_list.is_empty() {
                    l.flags &= !LF_BUSY;
                    c.stma(l, &STBL22A, &STBL22S);
                }
            }
        }
        self.purge();
    }

    /// Ms until the next timer expires; None if none runs.
    pub fn next_timeout(&self) -> Option<u32> {
        let c = &self.core;
        // the end of the hold after the last slave link (while there is one, its own timer)
        let slave = self.links.iter().any(|l| l.slave());
        let gate = if !slave && c.dama_until > c.now { (c.dama_until - c.now) as u32 } else { 0 };
        self.links
            .iter()
            .filter(|l| !l.pending && l.state != State::Disconnected)
            .flat_map(|l| {
                if l.slave() {
                    [l.dama_t, 0, 0]
                } else {
                    [l.t1, if l.rs_type != 0 { l.t2 } else { 0 }, l.t3]
                }
            })
            .chain([gate])
            .filter(|&t| t > 0)
            .min()
    }

    /// A DAMA master controls the port: it sends only when polled. The device should then
    /// send as soon as the channel is free, the master expects the answer at once.
    pub fn dama(&self) -> bool {
        self.core.now < self.core.dama_until
    }

    /// The frames to send (without FCS), oldest first. Under DAMA they are the transmission a
    /// poll of the master has released; the next one waits for the next poll.
    pub fn take_outbox(&mut self) -> Vec<Vec<u8>> {
        let out = std::mem::take(&mut self.core.outbox);
        // a poll that brought no frame (an S frame in link setup, a connect refused without
        // answer) releases nothing beyond this round; only an incoming connect the host has
        // not answered yet keeps the release for its UA or DM
        if !out.is_empty() || !self.links.iter().any(|l| l.pending) {
            self.core.released = false;
        }
        out
    }

    /// The events for the host, oldest first.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.core.events)
    }

    pub fn has_output(&self) -> bool {
        !self.core.outbox.is_empty() || !self.core.events.is_empty()
    }
}

/// Kind and sequence numbers of a frame to send, from its control field.
fn finish(mut g: Frame) -> Frame {
    g.kind = FrameKind::from_ctl(g.ctl);
    if !g.ext {
        g.nr = g.ctl >> 5;
        g.ns = (g.ctl >> 1) & 0x07;
    }
    g
}

/// The data of an I frame taken in sequence: text goes to the host, and so does a longer data
/// unit sent in segments (PID 0x08, AX.25 2.2, 6.6) once it is whole, if it is text. The
/// first segment has the header F*128 + segments to come and the PID of the whole, the others
/// the header only. A segment missing, or another frame between them, loses the whole.
fn take_data(l: &mut Link, info: Vec<u8>, pid: u8) {
    l.i_received = l.i_received.wrapping_add(1);
    if pid != PID_SEGMENT {
        l.seg = None;
        if pid == PID_TEXT {
            l.rcvd_list.push_back(info);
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
        && let Some((d, p, _)) = l.seg.take()
        && p == PID_TEXT
    {
        l.rcvd_list.push_back(d);
    }
}

fn is_s(kind: FrameKind) -> bool {
    matches!(kind, FrameKind::RR | FrameKind::RNR | FrameKind::REJ | FrameKind::SREJ)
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

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02X}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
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
            ctl: CTL_SABM | CTL_PF,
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
