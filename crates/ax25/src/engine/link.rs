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

pub(super) struct Link {
    pub(super) handle: u32,
    pub(super) state: State,
    /// Incoming SABM, not yet answered.
    pub(super) pending: bool,
    pub(super) pending_pf: bool,
    pub(super) my: Callsign,
    pub(super) peer: Callsign,
    /// Towards the other station.
    pub(super) via: Vec<Digi>,
    pub(super) vs: u8,
    pub(super) vr: u8,
    pub(super) va: u8,
    pub(super) ltxd_nr: u8,
    pub(super) old_vs: u8,
    pub(super) rtt_nr: u8,
    /// Ms of the round trip measurement before the frame could have gone out.
    pub(super) rtt_skip: u32,
    pub(super) flags: u8,
    // remaining ms, 0 = off
    pub(super) t1: u32,
    pub(super) t2: u32,
    pub(super) t3: u32,
    pub(super) rtt: u32,
    pub(super) srtt: u32,
    pub(super) irtt: u32,
    pub(super) it1: u32,
    pub(super) tries: u32,
    /// ms since the first unanswered poll (while `tries` > 0).
    pub(super) outage: u32,
    pub(super) n2: u32,
    pub(super) k: u32,
    /// Response to send when T2 expires; 0 = none.
    pub(super) rs_type: u8,
    pub(super) frmr: [u8; 3],
    /// I frames: the unacknowledged ones first, then the unsent.
    pub(super) send_list: VecDeque<Vec<u8>>,
    /// Received, not yet passed to the host.
    pub(super) rcvd_list: VecDeque<Vec<u8>>,
    /// Frame collector: I frames received out of sequence (info and PID) by N(S).
    pub(super) coll: Vec<Option<(Vec<u8>, u8)>>,
    /// Fingerprint of the last I frame taken with this N(S) (0: none): a repeated old frame
    /// does not go into the collector.
    pub(super) took: Vec<u64>,
    /// AX.25 2.2 with modulo 128 (set up with SABME).
    pub(super) ext: bool,
    /// An own reset of a 2.2 link (instead of an FRMR) waits for its UA: no CONNECTED then.
    pub(super) resetting: bool,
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
    /// DAMA slave: the other station is a DAMA master (its frames carry the DAMA bit).
    pub(super) dama: bool,
    /// DAMA slave: ms until the link works without DAMA again unless the master is heard.
    pub(super) dama_t: u32,
    /// The S or U frame waiting while the port is held (the latest one); an S frame gets the
    /// current N(R) when it goes out.
    pub(super) pending_ctl: Option<Frame>,
    /// The last SABM or DISC went with poll: only a DM with final answers it.
    pub(super) u_poll: bool,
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
    pub(super) fn count_sent(&mut self, i: usize) {
        self.i_sent = self.i_sent.wrapping_add(1);
        if i < self.sent_once {
            self.i_resent = self.i_resent.wrapping_add(1);
        } else {
            self.sent_once = i + 1;
        }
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

    /// A DAMA slave link whose timers rest while the master polls; not once its DISC is due:
    /// the master polls no link it has cleared, so T1 repeats the DISC.
    pub(super) fn slave(&self) -> bool {
        self.dama && self.state != State::DisconnectRequest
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
