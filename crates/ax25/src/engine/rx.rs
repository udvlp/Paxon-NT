//! Receiving: digipeating, the frames of a link, XID, SREJ and the U frames.

use super::*;

impl Core {
    /// True: the frame still has to be repeated by a digipeater and is not for us; repeats it
    /// if we are the next digipeater.
    pub(super) fn digipeat(&mut self, raw: &[u8], f: &Frame) -> bool {
        let Some(idx) = f.via.iter().position(|d| !d.repeated) else { return false };
        if self.params.digipeat && self.is_own(&f.via[idx].call) {
            let mut s = raw.to_vec();
            s[20 + 7 * idx] |= 0x80;
            let mut g = f.clone();
            g.via[idx].repeated = true;
            self.repeat(s, g);
        }
        true
    }

    /// Sends a frame of another station on.
    pub(super) fn repeat(&mut self, raw: Vec<u8>, f: Frame) {
        // a DAMA master repeats between two users
        if self.gated() && (self.master.is_some() || !self.digi_released(&f)) {
            self.held.push(Held::Raw(raw, f));
        } else {
            self.put_built(raw, f.clone());
            self.digi_answer_window(&f);
        }
    }

    /// DAMA, a frame to repeat on a held port: true if it goes out at once. A frame of the
    /// master goes in the transmission the master has given it (as DB2OS made TheFirmware
    /// do in 1991; DG2FEF took it back); a station the master has polled through us answers
    /// it at once (see `digi_answer_window`). Anything else waits for the release.
    pub(super) fn digi_released(&self, f: &Frame) -> bool {
        f.dama || self.answers_master(f)
    }

    /// The frame belongs to the answer of a station the master has polled through us.
    pub(super) fn answers_master(&self, f: &Frame) -> bool {
        self.digi_answer.as_ref().is_some_and(|(station, master, until)| {
            self.now <= *until && f.src == *station && f.dest == *master
        })
    }

    /// DAMA, after repeating a frame: a poll of the master opens the window for the answer of
    /// the station polled, from when the repeated poll can have gone out; each frame of the
    /// answer keeps it open.
    pub(super) fn digi_answer_window(&mut self, f: &Frame) {
        let until = self.now.max(self.on_air_until) + DAMA_DIGI_ANSWER;
        if f.dama && f.cmd && f.pf {
            self.digi_answer = Some((f.dest, f.src, until));
        } else if self.answers_master(f)
            && let Some(w) = &mut self.digi_answer
        {
            w.2 = until;
        }
    }

    pub(super) fn receive(&mut self, l: &mut Link) {
        self.dama_rx(l);
        if l.t3.is_running() {
            self.set_t3(l);
        }
        let st = l.state;
        let kind = self.rx.kind();
        if st >= State::InfoTransfer
            && matches!(
                kind,
                FrameKind::I | FrameKind::RR | FrameKind::RNR | FrameKind::REJ | FrameKind::SREJ
            )
        {
            l.flags.peer_up = true;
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
                    if self.rx.pf {
                        l.polls = (l.polls + 1).min(POLLS_MAX);
                    }
                    l.poll.data();
                }
                // The host takes nothing and the other station ignores our RNR: nothing more
                // is kept. V(R) stays, so the frame is not acknowledged and comes again after
                // the busy state; the answer is RNR (TheFirmware has no such limit).
                if st >= State::InfoTransfer && l.rcvd_list.len() >= RCVD_MAX {
                    if !l.flags.busy {
                        l.flags.busy = true;
                        self.stma(l, &NO_ACTS, &STBL21S);
                    }
                    if self.rx.pf {
                        self.send_s(l, Supervisory::Rnr, false);
                    } else {
                        self.set_t2(l, Supervisory::Rnr);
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
                    l.coll[self.rx_ns() as usize] = Some((self.rx.info.clone(), self.rx.pid));
                    return;
                }
                let keep = st >= State::InfoTransfer && !l.flags.disc_after_data;
                if keep {
                    if l.node || matches!(self.rx.pid, PID_TEXT | PID_SEGMENT) {
                        l.flags.got_i = true;
                    }
                    self.take_data(l, self.rx.info.clone(), self.rx.pid);
                }
                if st >= State::InfoTransfer {
                    let ns = self.rx_ns() as usize;
                    l.took[ns] = fingerprint(&self.rx.info, self.rx.pid);
                    l.coll[ns] = None;
                    // V(R) moves past the collected frames that follow without a gap, whatever
                    // their PID; only text goes to the host
                    while let Some((d, pid)) = l.coll[l.vr as usize].take() {
                        l.took[l.vr as usize] = fingerprint(&d, pid);
                        if keep {
                            self.take_data(l, d, pid);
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
                    l.no_sabme = true;
                    return;
                }
                // our SABM with a number: a station that takes none
                if st == State::LinkSetup && !self.sabm_info(l).is_empty() {
                    l.short.plain = true;
                    self.send_command_u(l, Unnumbered::Sabm);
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
                // 4.3.3.8); a response is only monitored
                if self.rx.cmd {
                    let mut f = self.reply_frame(Some(l), Unnumbered::Test);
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
    pub(super) fn receive_xid(&mut self, l: &mut Link, st: State) {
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
            let mut f = self.reply_frame(Some(l), Unnumbered::Xid);
            f.info = self.xid_info(l, ext);
            self.emit(f);
            return;
        }
        if st >= State::InfoTransfer {
            let mut f = self.reply_frame(Some(l), Unnumbered::Frmr);
            f.info = vec![self.rx_ctl, (l.vr << 5) | (l.vs << 1), 0x01];
            self.emit(f);
        } else if self.rx.pf {
            self.do_action(l, POLL_ACTS[st as usize]);
        }
    }

    /// The parameters of an XID frame being processed (FI 0x82, GI 0x80): the other station's
    /// window (PI 8) and I field length (PI 6) limit what we send, the greater N2 (PI 10)
    /// applies; T1 stays our own (it follows the round trip). Returns whether the station asks
    /// for modulo 128 (PI 3, bit 11); None if the frame has no parameters.
    pub(super) fn apply_xid(&self, l: &mut Link) -> Option<bool> {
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
    pub(super) fn xid_info(&self, l: &Link, ext: bool) -> Vec<u8> {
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
    pub(super) fn receive_srej(&mut self, l: &mut Link, st: State) {
        l.rejects = l.rejects.wrapping_add(1);
        let nr = self.rx_nr();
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
    pub(super) fn send_again(&mut self, l: &mut Link, ns: u8) {
        let i = (ns.wrapping_sub(l.va) & l.m()) as usize;
        if self.gated() || i >= (l.vs.wrapping_sub(l.va) & l.m()) as usize {
            return;
        }
        let Some(d) = l.send_list.get(i).cloned() else { return };
        self.flush_t2_before_i(l);
        l.ltxd_nr = l.vr;
        let f = Core::i_frame(l, false, ns, d);
        self.count_sent(l, i);
        self.put_link(l, f);
        // which copy an acknowledgement answers is not known: no round trip sample
        l.rtt = 0;
        if !l.t1.is_running() {
            self.set_t1(l);
        }
        self.clr_t2(l);
        l.t3 = Timer::STOPPED;
    }

    /// Our SABME has been refused (FRMR, DM) or not answered: SABM, as a station before 2.2
    /// expects it.
    pub(super) fn fall_back(&mut self, l: &mut Link) {
        self.set_modulo(l, false);
        self.res_lnk(l);
        self.send_command_u(l, Unnumbered::Sabm);
    }

    /// The other station has answered our SABM(E) or sent its own at the same time: the link
    /// is up (CONNECTED, but not after an own reset of a 2.2 link, which has been reported).
    pub(super) fn link_up(&mut self, l: &mut Link) {
        let resetting = std::mem::take(&mut l.resetting);
        // a reset keeps own busy and a disconnect asked for after the data (`reset_data`)
        let keep = if resetting { l.flags.kept_on_reset() } else { Flags::default() };
        self.res_lnk(l);
        l.flags = keep;
        // the round trip of the path as at the connect (digipeaters)
        self.set_isrtt(l);
        if !resetting {
            self.new_event(EventKind::Connected, Some(l));
        }
    }

    /// AX.25 2.2 sends no FRMR: an error sets the link up again with SABME (C4.3, "establish
    /// data link"). The host sees a link reset.
    pub(super) fn reset_link(&mut self, l: &mut Link) {
        self.reset_data(l);
        self.new_event(EventKind::LinkReset { remote: false }, Some(l));
        l.resetting = true;
        self.send_command_u(l, Unnumbered::Sabme);
        l.state = State::LinkSetup;
    }

    pub(super) fn receive_u(&mut self, l: &mut Link, st: State) {
        let v20 = self.params.ax25_version() == Version::V20;
        match self.rx.kind() {
            FrameKind::SABM | FrameKind::SABME if self.rx.kind() == FrameKind::SABM || !v20 => {
                let ext = self.rx.kind() == FrameKind::SABME;
                if ext {
                    l.short = Short::default();
                } else {
                    self.sabm_number(l);
                }
                match st {
                    State::Disconnected => {
                        let free = self.active_links < self.params.max_links;
                        if self.rx.v2 && (l.node || free && self.is_own(&self.rx.dest)) {
                            // the host decides (accept, refuse)
                            self.set_modulo(l, ext);
                            l.handle = self.next_handle;
                            self.next_handle += 1;
                            l.phase = Phase::Incoming { poll: self.rx.pf };
                            if ext {
                                self.new_event(EventKind::TakesSabme(true), Some(l));
                            }
                            let kind = if l.node {
                                EventKind::NodeIncoming {
                                    my: l.my,
                                    peer: l.peer,
                                    via: l.via.clone(),
                                }
                            } else {
                                EventKind::Incoming
                            };
                            self.new_event(kind, Some(l));
                        } else {
                            self.connect_request();
                            self.send_reply_u(Some(l), Unnumbered::Dm);
                        }
                        return;
                    }
                    State::LinkSetup => {
                        // both stations connect at the same time
                        if !same_path(&reverse_path(&self.rx.via), &l.via) || !self.rx.v2 {
                            self.event_reason(l, Reason::Busy);
                            self.clr_lnk(l);
                            self.send_reply_u(Some(l), Unnumbered::Dm);
                            l.state = State::Disconnected;
                            return;
                        }
                        if ext {
                            self.new_event(EventKind::TakesSabme(true), Some(l));
                        }
                        // Our SABM and its SABME cross: it goes on with modulo 8 and answers
                        // once it has our SABM. A UA would tell it to take modulo 128.
                        if ext && !l.ext {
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
                        self.send_reply_u(Some(l), Unnumbered::Dm);
                        l.state = State::Disconnected;
                        return;
                    }
                    _ => {
                        // A SABM before the other station has sent anything on the link repeats
                        // the connect (the UA got lost): the link stays as it is.
                        if (l.flags.got_i || l.flags.peer_up) || l.ext != ext {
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
                    self.send_reply_u(Some(l), Unnumbered::Dm);
                    return;
                }
                // (X)NET refuses our SABME so while it connects itself: SABM follows, as after a
                // DM (it takes a SABME all the same, so `no_sabme` stays as it is)
                if st == State::LinkSetup && l.ext && !l.resetting {
                    self.send_reply_u(Some(l), Unnumbered::Dm);
                    self.fall_back(l);
                    return;
                }
                if st == State::LinkSetup {
                    self.event_reason(l, Reason::Busy);
                    self.clr_lnk(l);
                } else {
                    self.deliver(l, true);
                    self.mclrlk(l);
                }
                self.stma(l, &STBL09A, &ALL_DISCONNECTED);
            }

            FrameKind::UA => {
                if st < State::RejSent {
                    if st == State::LinkSetup {
                        let initial = !l.resetting;
                        if initial && (l.ext || l.no_sabme) {
                            self.new_event(EventKind::TakesSabme(l.ext), Some(l));
                        }
                        self.ua_number(l);
                        self.link_up(l);
                        // the station that connects with SABME offers its parameters (AX.25
                        // 2.2, C4.3)
                        if initial && l.ext {
                            // (a DAMA master polls in the turn of the link only)
                            let poll = self.master.is_none();
                            let mut f = Core::link_frame(l, true, poll, Unnumbered::Xid);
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
                    l.no_sabme = true;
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
                self.stma(l, &NO_ACTS, &ALL_DISCONNECTED);
            }

            FrameKind::SABME => {
                if st == State::Disconnected {
                    // AX.25 2.2 stations fall back to SABM after an FRMR
                    if self.rx.cmd && (l.node || self.is_own(&self.rx.dest)) {
                        l.frmr = [self.rx_ctl, 0, 0x01];
                        self.send_frmr(l);
                    }
                } else {
                    self.sd_frmr(l, 0x01);
                }
            }

            _ => self.sd_frmr(l, 0x01),
        }
    }

    /// A frame of a station whose connect the host has not answered yet. It may connect again,
    /// after a new start or with SABM because its SABME got no answer: the UA answers the last
    /// one, so the link takes its modulo.
    pub(super) fn receive_waiting(&self, l: &mut Link) {
        let ext = match self.rx.kind() {
            FrameKind::SABM => false,
            FrameKind::SABME if self.params.ax25_version() != Version::V20 => true,
            _ => return,
        };
        self.set_modulo(l, ext);
        if ext {
            l.short = Short::default();
        } else {
            self.sabm_number(l);
        }
        l.phase = Phase::Incoming { poll: self.rx.pf };
    }

    pub(super) fn connect_request(&mut self) {
        let path = self.rx.src.to_string();
        self.events.push(Event {
            handle: 0,
            my_call: String::new(),
            path,
            kind: EventKind::ConnectRequest,
        });
    }
}
