//! A link: its state, sequence numbers, timers and frames on the way.

use super::*;

/// What to do with a received I frame.
#[derive(PartialEq, Eq)]
pub(super) enum NextI {
    Discard,
    /// The expected one (or no information transfer).
    Take,
    /// Into the frame collector.
    Collect,
}

/// Whether the host has the link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    /// An incoming SABM waits for [`Engine::accept`] or [`Engine::refuse`]; `poll`: it came
    /// with poll.
    Incoming { poll: bool },
    /// The host has the link.
    Host,
}

/// What the link has noted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Flags {
    /// An I frame has been received on this link.
    pub(super) got_i: bool,
    /// T1 expired: the running round trip measurement is invalid.
    pub(super) dirty: bool,
    /// After REJ: one I frame at a time.
    pub(super) one_by_one: bool,
    /// Own busy.
    pub(super) busy: bool,
    /// Disconnect when everything has been sent.
    pub(super) disc_after_data: bool,
    /// An I or S frame came in information transfer: the other station has the UA, a SABM
    /// from it is a link reset and not a repeated SABM.
    pub(super) peer_up: bool,
    /// Restored after a restart, and the other station has not answered our poll yet: it may
    /// still send frames again that were taken before the restart ([`Link::took`] does not
    /// have them).
    pub(super) restored: bool,
}

impl Flags {
    /// What a link reset keeps: own busy and a disconnect asked for after the data.
    pub(super) fn kept_on_reset(self) -> Flags {
        Flags { busy: self.busy, disc_after_data: self.disc_after_data, ..Flags::default() }
    }
}

/// A timer: the ms left, or stopped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Timer(Option<NonZeroU32>);

impl Timer {
    pub(super) const STOPPED: Timer = Timer(None);

    /// A timer running `ms` (0: stopped).
    pub(super) fn ms(ms: u32) -> Timer {
        Timer(NonZeroU32::new(ms))
    }

    pub(super) fn is_running(self) -> bool {
        self.0.is_some()
    }

    /// The ms left; None when stopped.
    pub(super) fn left(self) -> Option<u32> {
        self.0.map(NonZeroU32::get)
    }

    /// Lets `dt` ms pass. True: the timer has expired (or was stopped); it is stopped then.
    pub(super) fn run(&mut self, dt: u32) -> bool {
        match self.left() {
            Some(t) if t > dt => {
                *self = Timer::ms(t - dt);
                false
            }
            _ => {
                *self = Timer::STOPPED;
                true
            }
        }
    }
}

/// The information field of an I frame and its PID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Info {
    pub(super) pid: u8,
    pub(super) data: Vec<u8>,
}

impl Info {
    pub(super) fn text(data: Vec<u8>) -> Info {
        Info { pid: PID_TEXT, data }
    }
}

pub(super) struct Link {
    pub(super) handle: u32,
    /// A link of the node ([`Engine::set_node_calls`]): every PID goes to the host.
    pub(super) node: bool,
    pub(super) state: State,
    pub(super) phase: Phase,
    pub(super) my: Callsign,
    pub(super) peer: Callsign,
    /// Towards the other station, with the H bits our frames carry: none but on a link of the
    /// node, whose frames start at its place in the path.
    pub(super) via: Vec<Digi>,
    pub(super) vs: u8,
    pub(super) vr: u8,
    pub(super) va: u8,
    pub(super) ltxd_nr: u8,
    pub(super) old_vs: u8,
    pub(super) rtt_nr: u8,
    /// Ms of the round trip measurement before the frame could have gone out.
    pub(super) rtt_skip: u32,
    /// The last frame of the link, and those T1 and the round trip measurement wait for, by
    /// their number among all sent ([`Engine::frames_out`]).
    pub(super) last_frame: u64,
    pub(super) t1_frame: u64,
    pub(super) rtt_frame: u64,
    /// How long T1 has rested because its frame had not gone out (ms).
    pub(super) rested: u32,
    pub(super) flags: Flags,
    pub(super) t1: Timer,
    /// Runs while `rs_type` waits; stopped then: the response goes at the next `advance`.
    pub(super) t2: Timer,
    pub(super) t3: Timer,
    /// Runs while data waits for a station that is not ready to receive, then it is polled; and
    /// how long it has run last.
    pub(super) busy_poll: Timer,
    pub(super) busy_wait: u32,
    pub(super) rtt: u32,
    pub(super) srtt: u32,
    pub(super) irtt: u32,
    pub(super) it1: u32,
    pub(super) tries: u32,
    /// ms since the first unanswered poll (while `tries` > 0).
    pub(super) outage: u32,
    pub(super) n2: u32,
    pub(super) k: u32,
    /// Response to send when T2 expires.
    pub(super) rs_type: Option<Supervisory>,
    pub(super) frmr: [u8; 3],
    /// I frames: the unacknowledged ones first, then the unsent.
    pub(super) send_list: VecDeque<Info>,
    /// Received, not yet passed to the host.
    pub(super) rcvd_list: VecDeque<Info>,
    /// Frame collector: I frames received out of sequence (info and PID) by N(S).
    pub(super) coll: Vec<Option<(Vec<u8>, u8)>>,
    /// Fingerprint of the last I frame taken with this N(S) (0: none): a repeated old frame
    /// does not go into the collector.
    pub(super) took: Vec<u64>,
    /// AX.25 2.2 with modulo 128 (set up with SABME).
    pub(super) ext: bool,
    /// An own reset of a 2.2 link (instead of an FRMR) waits for its UA: no CONNECTED then.
    pub(super) resetting: bool,
    /// Our SABME has been refused or not answered, a SABM has followed.
    pub(super) no_sabme: bool,
    /// Our XID command waits for its answer.
    pub(super) xid_sent: bool,
    /// The other station's window (k) and I field length (N1) from XID.
    pub(super) peer_k: u32,
    pub(super) peer_n1: usize,
    /// Segments of a longer data unit received so far: data, PID, segments still to come.
    pub(super) seg: Option<(Vec<u8>, u8, u8)>,
    /// Frames the host still takes.
    pub(super) host_room: i64,
    /// The last I frame received, for the air time.
    pub(super) last_i: Option<LastI>,
    /// The burst of I frames handed over last, while it is not acknowledged whole.
    pub(super) burst: Option<Burst>,
    /// Length of the last two I frames received.
    pub(super) rx_bytes: usize,
    pub(super) prev_bytes: usize,
    /// Whether the other station ends its bursts with a poll: grows with every I frame with
    /// poll, shrinks when T2 expires.
    pub(super) polls: u8,
    /// DAMA slave: the other station is a DAMA master (its frames carry the DAMA bit).
    pub(super) dama: bool,
    /// DAMA slave: ms until the link works without DAMA again unless the master is heard.
    pub(super) dama_t: Timer,
    /// The S or U frame waiting while the port is held (the latest one); an S frame gets the
    /// current N(R) when it goes out.
    pub(super) pending_ctl: Option<Frame>,
    /// The last SABM or DISC went with poll: only a DM with final answers it.
    pub(super) u_poll: bool,
    /// DAMA master: when the link is polled.
    pub(super) poll: Polled,
    /// Header compression: the numbers of the link.
    pub(super) short: Short,
    /// How many frames at the start of `send_list` have gone out at least once.
    pub(super) sent_once: usize,
    /// Counters for the host ([`LinkInfo`]).
    pub(super) i_sent: u32,
    pub(super) i_resent: u32,
    pub(super) i_received: u32,
    pub(super) rejects: u32,
}

/// An I frame received: when (ms), its N(S), and the frames sent until then.
#[derive(Clone, Copy)]
pub(super) struct LastI {
    pub(super) at: u64,
    pub(super) ns: u8,
    pub(super) sent: u64,
}

impl Link {
    pub(super) fn new(my: Callsign, peer: Callsign, via: Vec<Digi>) -> Link {
        Link {
            handle: 0,
            node: false,
            state: State::Disconnected,
            phase: Phase::Host,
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
            last_frame: 0,
            t1_frame: 0,
            rtt_frame: 0,
            rested: 0,
            flags: Flags::default(),
            t1: Timer::STOPPED,
            t2: Timer::STOPPED,
            t3: Timer::STOPPED,
            busy_poll: Timer::STOPPED,
            busy_wait: 0,
            rtt: 0,
            srtt: 0,
            irtt: 0,
            it1: 0,
            tries: 0,
            outage: 0,
            n2: 0,
            k: 0,
            rs_type: None,
            frmr: [0; 3],
            send_list: VecDeque::new(),
            rcvd_list: VecDeque::new(),
            coll: vec![None; 8],
            took: vec![0; 8],
            ext: false,
            resetting: false,
            no_sabme: false,
            xid_sent: false,
            peer_k: 127,
            peer_n1: MAX_INFO,
            seg: None,
            host_room: 16,
            last_i: None,
            burst: None,
            rx_bytes: 0,
            prev_bytes: 0,
            polls: 0,
            dama: false,
            dama_t: Timer::STOPPED,
            pending_ctl: None,
            u_poll: false,
            poll: Polled::default(),
            short: Short::default(),
            sent_once: 0,
            i_sent: 0,
            i_resent: 0,
            i_received: 0,
            rejects: 0,
        }
    }

    /// The other station has sent an RNR last, and no poll waits for its answer.
    pub(super) fn is_peer_busy(&self) -> bool {
        matches!(
            self.state,
            State::RemoteBusy | State::BothBusy | State::RejSentRemoteBusy | State::RejSentBothBusy
        )
    }

    /// Runs the timer of the poll for a station that is not ready to receive as long as data
    /// waits for it. `on`: the own timers run.
    pub(super) fn time_busy_poll(&mut self, on: bool) {
        let polled = matches!(self.state, State::WaitAckRemoteBusy | State::WaitAckBothBusy);
        if !on || self.send_list.is_empty() || !self.is_peer_busy() && !polled {
            (self.busy_poll, self.busy_wait) = (Timer::STOPPED, 0);
        } else if !polled && !self.t1.is_running() && !self.busy_poll.is_running() {
            self.busy_wait = match self.busy_wait {
                0 => self.it1.clamp(BUSY_POLL, BUSY_POLL_MAX),
                t => (t * 2).min(BUSY_POLL_MAX),
            };
            self.busy_poll = Timer::ms(self.busy_wait);
        }
    }

    /// The digipeater of the path in whose place we send, if any: the other station's frames
    /// reach us when it is that one's turn to repeat them. With the two calls it names the
    /// link.
    pub(super) fn through(&self) -> Option<Callsign> {
        self.via.iter().rev().find(|d| d.repeated).map(|d| d.call)
    }

    /// Counts the I frame at `i` in `send_list` going out. True: it has gone out before.
    pub(super) fn count_sent(&mut self, i: usize) -> bool {
        self.i_sent = self.i_sent.wrapping_add(1);
        let again = i < self.sent_once;
        if again {
            self.i_resent = self.i_resent.wrapping_add(1);
        } else {
            self.sent_once = i + 1;
        }
        again
    }

    /// The mask of sequence numbers: 7 (modulo 8) or 127 (modulo 128).
    pub(super) fn m(&self) -> u8 {
        if self.ext { 0x7F } else { 0x07 }
    }

    /// Empties the frame collector (one place per sequence number) and the segments.
    pub(super) fn clear_collector(&mut self) {
        let n = self.m() as usize + 1;
        self.coll = vec![None; n];
        self.took = vec![0; n];
        self.seg = None;
    }

    pub(super) fn path(&self) -> String {
        let mut s = self.peer.to_string();
        if !self.via.is_empty() {
            s.push(' ');
            s.push_str(&via_to_string(&self.via, false));
        }
        s
    }

    /// A DAMA slave link whose timers rest while the master polls; not once its DISC has gone
    /// out: the master polls no link it has cleared, so T1 repeats the DISC.
    pub(super) fn slave(&self) -> bool {
        let disc_waits = self.pending_ctl.is_some() && self.tries == 0;
        self.dama && (self.state != State::DisconnectRequest || disc_waits)
    }

    /// An incoming SABM waits for the host.
    pub(super) fn incoming(&self) -> bool {
        matches!(self.phase, Phase::Incoming { .. })
    }

    pub(super) fn is_wait_ack(&self) -> bool {
        matches!(
            self.state,
            State::WaitAck
                | State::WaitAckDeviceBusy
                | State::WaitAckRemoteBusy
                | State::WaitAckBothBusy
        )
    }
}
