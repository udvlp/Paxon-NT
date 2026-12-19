//! The host side of the engine: links made and ended, data, frames in, time.

use super::*;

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

    pub(super) fn link_index(&self, handle: u32) -> Option<usize> {
        self.links.iter().position(|l| l.handle == handle)
    }

    pub(super) fn find_link(&self, my: &Callsign, peer: &Callsign) -> Option<usize> {
        self.links.iter().position(|l| l.my == *my && l.peer == *peer)
    }

    /// Removes the links that have ended. A frame one of them still has to send (held while the
    /// port is held: a UA to a DISC, a DM, its own DISC) waits with the frames without a link.
    pub(super) fn purge(&mut self) {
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
