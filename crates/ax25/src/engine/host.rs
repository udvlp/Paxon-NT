//! The host side of the engine: links made and ended, data, frames in, time.

use super::*;

impl Engine {
    pub fn new() -> Engine {
        Engine {
            links: Vec::new(),
            core: Core {
                params: Params::default(),
                own: Vec::new(),
                node: Vec::new(),
                guests: Vec::new(),
                next_handle: 1,
                monitoring: false,
                outbox: Vec::new(),
                events: Vec::new(),
                rx: Frame::default(),
                rx_ctl: 0,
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
                waiting: false,
                waited: 0,
                gone: None,
                old_stations: Vec::new(),
                counts: Counts::default(),
                own_air: 0,
                released: false,
                held: Vec::new(),
                master: None,
                compression: None,
                rx_number: 0,
                free_number: 0,
                digi_answer: None,
            },
            last_tick: None,
        }
    }

    /// Sets the parameters (clamped to valid values). Links that are up take over what differs
    /// from before: the window, the tries and T3 at once, the others with the next frame they
    /// matter for. T1 goes on following the round trip, and the version is for new links.
    pub fn set_params(&mut self, params: Params) {
        let old = std::mem::replace(&mut self.core.params, params.clamped());
        let c = &self.core;
        let new = &c.params;
        let window = |p: &Params| (p.max_frame, p.max_frame_ext, p.window);
        for l in &mut self.links {
            if window(&old) != window(new) {
                l.k = match new.window {
                    Window::Fixed => c.k_max(l),
                    _ => l.k.min(c.k_max(l)),
                };
            }
            if old.n2 != new.n2 {
                l.n2 = new.n2;
            }
            // (a DAMA master asks its users itself)
            let idle = l.state >= State::InfoTransfer && !l.t1.is_running() && c.master.is_none();
            if old.t3 != new.t3 && (l.t3.is_running() || idle) {
                c.set_t3(l);
            }
        }
    }

    pub fn params(&self) -> &Params {
        &self.core.params
    }

    /// The speed of the radio channel in bit/s, as set or measured; None: there is none, or too
    /// little has been received to say.
    pub fn air_rate(&self) -> Option<u32> {
        if let crate::AirTime::Rate(bps) = self.core.params.air {
            return Some(bps);
        }
        let us = self.core.byte_time()?.max(1);
        u32::try_from(8_000_000 / us).ok()
    }

    /// Own calls with SSID ("DG1FAZ-3"): incoming connects, digipeater. Invalid ones are skipped.
    pub fn set_own_calls<S: AsRef<str>>(&mut self, calls: &[S]) {
        self.core.own = calls.iter().filter_map(|c| Callsign::parse(c.as_ref())).collect();
    }

    /// The calls of the node on this port; none (as at the start): no node. Connects to them
    /// and frames they are to repeat go to the host as the node's events (see [`EventKind`]);
    /// they come before the own calls and need no `R 1`.
    pub fn set_node_calls(&mut self, calls: &[Callsign]) {
        self.core.node = calls.to_vec();
    }

    pub fn node_calls(&self) -> &[Callsign] {
        &self.core.node
    }

    /// The calls of other programs that have their links through this engine; none at the
    /// start. Connects to them go to the host as those to the node ([`EventKind::NodeIncoming`],
    /// no digipeater marked), unless the call is an own one too.
    pub fn set_guest_calls(&mut self, calls: &[Callsign]) {
        self.core.guests = calls.to_vec();
    }

    pub fn guest_calls(&self) -> &[Callsign] {
        &self.core.guests
    }

    /// The paths to stations ("DB0ABC-5 DB0DIG") that take no SABME, as
    /// [`EventKind::TakesSabme`] has told before: own connects to them send SABM at once, also
    /// with `@V 2`.
    pub fn set_old_stations(&mut self, paths: Vec<String>) {
        self.core.old_stations = paths;
    }

    pub fn old_stations(&self) -> &[String] {
        &self.core.old_stations
    }

    /// Monitor events for every received and sent frame.
    pub fn set_monitoring(&mut self, on: bool) {
        self.core.monitoring = on;
    }

    pub(super) fn link_index(&self, handle: u32) -> Option<usize> {
        self.links.iter().position(|l| l.handle == handle)
    }

    /// The link between the two calls; `through`: see [`Link::through`].
    pub(super) fn find_link(
        &self,
        my: &Callsign,
        peer: &Callsign,
        through: Option<Callsign>,
    ) -> Option<usize> {
        self.links.iter().position(|l| l.my == *my && l.peer == *peer && l.through() == through)
    }

    /// Removes the links that have ended. A frame one of them still has to send (held while the
    /// port is held: a UA to a DISC, a DM, its own DISC) waits with the frames without a link.
    pub(super) fn purge(&mut self) {
        let c = &mut self.core;
        self.links.retain_mut(|l| {
            let keep = l.state != State::Disconnected || l.incoming();
            if !keep && let Some(f) = l.pending_ctl.take() {
                let number = c.short_number(l, &f);
                c.held.push(Held::Own(f, number));
            }
            keep
        });
    }

    /// C: sets up a link from `my_call` to `path` ("CALL DIGI DIGI"); returns its handle.
    pub fn connect(&mut self, my_call: &str, path: &str) -> Result<u32, ConnectError> {
        let my = Callsign::parse(my_call).ok_or(ConnectError::BadCall)?;
        let (peer, via) = parse_path(path).ok_or(ConnectError::BadCall)?;
        self.set_up(Link::new(my, peer, via))
    }

    /// Sets up a link of the node (see [`Engine::set_node_calls`]) from `my`, which need not be
    /// an own call, to `peer`. The digipeaters of `via` up to the node itself are marked as
    /// repeated: the frames go out as if they had come that way. Without a mark they go out as
    /// from `my` itself. Returns the handle.
    pub fn connect_as(
        &mut self,
        my: Callsign,
        peer: Callsign,
        via: Vec<Digi>,
    ) -> Result<u32, ConnectError> {
        let valid = |c: &Callsign| c.is_valid();
        if !valid(&my) || !valid(&peer) || !via.iter().all(|d| valid(&d.call)) {
            return Err(ConnectError::BadCall);
        }
        if via.len() > MAX_DIGIS {
            return Err(ConnectError::BadCall);
        }
        self.set_up(Link { node: true, ..Link::new(my, peer, via) })
    }

    fn set_up(&mut self, mut l: Link) -> Result<u32, ConnectError> {
        if l.my == l.peer {
            return Err(ConnectError::BadCall);
        }
        if self.find_link(&l.my, &l.peer, l.through()).is_some() {
            return Err(ConnectError::Exists);
        }
        if self.core.compresses(&l) {
            l.short.own = self.free_number(&l.my, &l.peer, l.through());
        }
        let c = &mut self.core;
        c.init_link(&mut l);
        // (the next node takes the node's link through it, and FlexNet drops a SABME to another
        // station: SABM at once)
        let through = l.node && l.via.iter().any(|d| !d.repeated);
        let old = || c.old_stations.contains(&l.path());
        if c.params.ax25_version() == Version::Connect && !through && !old() {
            c.set_modulo(&mut l, true);
        }
        c.set_isrtt(&mut l);
        l.handle = c.next_handle;
        c.next_handle += 1;
        let sabm = if l.ext { Unnumbered::Sabme } else { Unnumbered::Sabm };
        c.send_command_u(&mut l, sabm);
        l.state = State::LinkSetup;
        let h = l.handle;
        self.links.push(l);
        Ok(h)
    }

    /// D: the first call ends the link after the data, the second (or `now`) at once.
    pub fn disconnect(&mut self, handle: u32, now: bool) {
        let Some(i) = self.link_index(handle) else { return };
        let (l, c) = (&mut self.links[i], &mut self.core);
        if l.incoming() {
            l.phase = Phase::Host;
        } else {
            match l.state {
                State::Disconnected => {}
                State::LinkSetup => {
                    c.send_command_u(l, Unnumbered::Disc);
                    c.end_keeping_disc(l, Reason::Normal);
                }
                State::DisconnectRequest => c.end_keeping_disc(l, Reason::Normal),
                _ => {
                    if l.flags.disc_after_data || now {
                        c.disc(l);
                    } else {
                        l.flags.disc_after_data = true;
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
        if l.incoming() {
            l.phase = Phase::Host;
        } else if l.state != State::Disconnected {
            if l.state != State::DisconnectRequest {
                c.send_command_u(l, Unnumbered::Disc);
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
        // a DAMA master has no one left to poll: the DISC frames wait for no turn
        if self.is_dama_master() {
            self.core.send_now();
        }
    }

    /// Answers an incoming SABM with UA: the link is in information transfer.
    pub fn accept(&mut self, handle: u32) {
        let Some(i) = self.link_index(handle) else { return };
        let (l, c) = (&mut self.links[i], &mut self.core);
        let Phase::Incoming { poll } = l.phase else { return };
        l.phase = Phase::Host;
        c.res_lnk(l);
        l.it1 = A3 * l.irtt;
        let info = c.ua_info(l);
        c.emit(Frame { info, ..Core::link_frame(l, false, poll, Unnumbered::Ua) });
        l.state = State::InfoTransfer;
    }

    /// Refuses an incoming SABM, with DM or silently.
    pub fn refuse(&mut self, handle: u32, send_dm: bool) {
        let Some(i) = self.link_index(handle) else { return };
        let (l, c) = (&mut self.links[i], &mut self.core);
        let Phase::Incoming { poll } = l.phase else { return };
        if send_dm {
            c.emit(Core::link_frame(l, false, poll, Unnumbered::Dm));
        }
        l.phase = Phase::Host;
        l.state = State::Disconnected;
        self.purge();
    }

    /// Queues data in I frames of [`MAX_INFO`] bytes (fewer if the other station asks so by
    /// XID); `process` sends them. False if the link does not take data (none, pending,
    /// disconnected, being cleared: the data would vanish with the link).
    pub fn send_data(&mut self, handle: u32, data: &[u8]) -> bool {
        let Some(l) = self.link_for_data(handle) else { return false };
        // I fields as long as the other station takes (XID), at most 256 octets
        let n = l.peer_n1.clamp(1, MAX_INFO);
        l.send_list.extend(data.chunks(n).map(|d| Info::text(d.to_vec())));
        true
    }

    /// Queues one I frame with `pid`. False if the link does not take data (see
    /// [`Engine::send_data`]) or the other station no information field this long
    /// ([`LinkInfo::max_info`]).
    pub fn send_info(&mut self, handle: u32, pid: u8, data: Vec<u8>) -> bool {
        match self.link_for_data(handle) {
            Some(l) if data.len() <= l.peer_n1.clamp(1, MAX_INFO) => {
                l.send_list.push_back(Info { pid, data });
                true
            }
            _ => false,
        }
    }

    /// The link, if it takes data.
    fn link_for_data(&mut self, handle: u32) -> Option<&mut Link> {
        let i = self.link_index(handle)?;
        let l = &mut self.links[i];
        let closed = l.incoming()
            || matches!(l.state, State::Disconnected | State::DisconnectRequest)
            || l.flags.disc_after_data;
        (!closed).then_some(l)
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
        // a poll would release a DAMA slave whose turn it is not
        let pf = self.core.params.ui_poll && !self.is_dama_master();
        let f = Frame {
            dest,
            src,
            via,
            control: Control::U(Unnumbered::Ui),
            v2: true,
            cmd: true,
            pf,
            pid: PID_TEXT,
            ..Frame::default()
        };
        let mut chunks: Vec<&[u8]> = text.chunks(MAX_INFO).collect();
        if chunks.is_empty() {
            chunks.push(&[]);
        }
        for c in chunks {
            self.core.emit(Frame { info: c.to_vec(), ..f.clone() });
        }
        true
    }

    /// Sends a TEST command with `info` ([`MAX_INFO`] bytes at most) from `my_call` to `path`,
    /// without a link (AX.25 2.2, 4.3.3.8). The answer, a TEST response with the same `info`,
    /// is told as a monitored frame only. Returns its place in the row of frames sent
    /// ([`Engine::is_out`]); None: a call is invalid.
    pub fn send_test(&mut self, my_call: &str, path: &str, info: &[u8]) -> Option<Mark> {
        let (src, (dest, via)) = (Callsign::parse(my_call)?, parse_path(path)?);
        let f = Frame {
            dest,
            src,
            via,
            control: Control::U(Unnumbered::Test),
            v2: true,
            cmd: true,
            // (as with a UI frame)
            pf: !self.is_dama_master(),
            info: info[..info.len().min(MAX_INFO)].to_vec(),
            ..Frame::default()
        };
        self.core.emit(f);
        Some(self.mark())
    }

    /// Sends a frame as it is, without a link: one to repeat ([`EventKind::NodeDigipeat`]), a
    /// UI frame with any PID. While the port is held it waits, unless it belongs to what a
    /// digipeater sends at once. A DAMA master marks it if it comes from a call of our own.
    /// False if it is no frame.
    pub fn send_frame(&mut self, raw: Vec<u8>) -> bool {
        let Some(f) = Frame::decode(&raw) else { return false };
        self.core.repeat(raw, f);
        true
    }

    /// Sends a frame of another layer 2 that uses this port, as it is: also one that is none of
    /// AX.25 as it stands (FlexNet's short frames).
    pub fn send_raw(&mut self, raw: Vec<u8>) {
        match Frame::decode(&raw) {
            Some(f) => self.core.repeat(raw, f),
            None => {
                self.core.outbox.push(raw);
                self.core.sent += 1;
            }
        }
    }

    pub fn link_info(&self, handle: u32) -> Option<LinkInfo> {
        let l = &self.links[self.link_index(handle)?];
        Some(LinkInfo {
            state: l.state,
            tries: l.tries,
            unack: l.send_list.len(),
            t1: l.it1,
            max_frame: l.k,
            max_info: l.peer_n1.clamp(1, MAX_INFO),
            dama: l.dama,
            srtt: l.srtt,
            i_sent: l.i_sent,
            i_resent: l.i_resent,
            i_received: l.i_received,
            rejects: l.rejects,
        })
    }

    /// What all links have carried since the last call.
    pub fn take_counts(&mut self) -> Counts {
        std::mem::take(&mut self.core.counts)
    }

    /// The links that are there or being set up: handle and other station. (Not those that
    /// nobody has accepted yet.)
    pub fn links(&self) -> Vec<(u32, String)> {
        let there = self.links.iter().filter(|l| !l.incoming() && l.state != State::Disconnected);
        there.map(|l| (l.handle, l.peer.to_string())).collect()
    }

    /// Removes the link without a frame and without an event.
    pub fn forget(&mut self, handle: u32) {
        if let Some(i) = self.link_index(handle) {
            self.links.remove(i);
        }
    }

    /// A received frame without FCS.
    pub fn input(&mut self, raw: &[u8]) {
        let of = if self.is_short(raw) {
            self.write_out(raw).and_then(|full| self.receive(&full, raw.len()))
        } else {
            let of = self.receive(raw, raw.len());
            if let Some((handle, true)) = of
                && matches!(self.core.rx.kind(), FrameKind::RR | FrameKind::RNR | FrameKind::REJ)
                && let Some(i) = self.link_index(handle)
            {
                self.core.short_again(&mut self.links[i]);
            }
            of
        };
        if let Some((handle, true)) = of
            && let Some(i) = self.link_index(handle)
        {
            self.core.heard_told(&mut self.links[i]);
        }
        let now = self.core.now;
        if let Some(m) = &mut self.core.master {
            match of {
                Some((handle, last)) => m.heard(handle, now, last),
                None => m.heard_other(now),
            }
        }
    }

    /// What the received frame `raw` means to this engine, which does nothing with it.
    pub fn concern(&self, raw: &[u8]) -> Concern {
        if self.is_short(raw) {
            return Concern::Link;
        }
        let Some(f) = Frame::decode(raw) else { return Concern::Nothing };
        let turn = f.via.iter().find(|d| !d.repeated).map(|d| d.call);
        let link = self.find_link(&f.dest, &f.src, turn).is_some();
        let c = &self.core;
        let answers = match turn {
            Some(t) if c.node.contains(&t) => {
                // (they belong to no link)
                if matches!(f.kind(), FrameKind::UI | FrameKind::TEST) {
                    return Concern::Answers;
                }
                true
            }
            Some(t) => {
                return if c.params.digipeat && c.is_own(&t) {
                    Concern::Answers
                } else {
                    Concern::Nothing
                };
            }
            None => {
                let refused = || self.links.iter().any(|l| !l.node && l.my == f.dest);
                c.is_for_host(&f.dest) || c.is_own(&f.dest) || f.pf && f.cmd && refused()
            }
        };
        match (link, answers) {
            (true, _) => Concern::Link,
            (false, true) => Concern::Answers,
            (false, false) => Concern::Nothing,
        }
    }

    /// A received frame another engine on the same channel deals with: for the monitor only.
    pub fn overhear(&mut self, raw: &[u8]) {
        let c = &mut self.core;
        if c.monitoring
            && let Some(f) = Frame::decode(raw)
        {
            c.event_monitor(f, false);
        }
        let now = c.now;
        if let Some(m) = &mut c.master {
            m.heard_other(now);
        }
    }

    /// A received frame with full header; `len`: its length on the air. Returns the link it
    /// belongs to and whether it answers a poll.
    fn receive(&mut self, raw: &[u8], len: usize) -> Option<(u32, bool)> {
        let mut f = Frame::decode(raw)?;
        // the digipeater whose turn it is; none: the frame has come to its destination
        let turn = f.via.iter().position(|d| !d.repeated);
        let through = turn.map(|i| f.via[i].call);
        let link = self.find_link(&f.dest, &f.src, through);
        // I and S frames of a modulo 128 link have a control field of two bytes
        if matches!(f.control, Control::I { .. } | Control::S { .. })
            && link.is_some_and(|i| self.links[i].ext && !self.links[i].incoming())
        {
            f = Frame::decode_mod(raw, true)?;
        }
        if self.core.monitoring {
            self.core.event_monitor(f.clone(), false);
        }
        // a call with other characters than A-Z and 0-9 (or blanks inside) is no station:
        // such a frame is only monitored
        if !(f.src.is_valid() && f.dest.is_valid() && f.via.iter().all(|d| d.call.is_valid())) {
            return None;
        }
        // a frame for the node to pass on: on one of its links, a connect, or to be repeated
        if let Some(turn) = turn
            && self.core.node.contains(&f.via[turn].call)
        {
            let connect = f.v2 && matches!(f.kind(), FrameKind::SABM | FrameKind::SABME);
            // (a UI or TEST frame belongs to no link)
            let beside = matches!(f.kind(), FrameKind::UI | FrameKind::TEST);
            if beside || link.is_none() && !connect {
                let mut raw = raw.to_vec();
                raw[20 + 7 * turn] |= 0x80;
                self.core.new_event(EventKind::NodeDigipeat(raw), None);
                return None;
            }
        } else if self.core.digipeat(raw, &f) {
            return None;
        }
        // header compression: the number of the link in a SABM or UA
        let of_node = match link {
            Some(i) => self.links[i].node,
            None => through.is_some() || self.core.is_for_host(&f.dest),
        };
        let mut number = 0;
        if self.core.compression.is_some()
            && of_node
            && let Some(n) = short::number(&f)
        {
            number = n;
            f.info.clear();
        }
        let free = if number == 0 { 0 } else { self.free_number(&f.dest, &f.src, through) };
        let of = link.map(|i| self.links[i].handle);
        let active = self.links.iter().filter(|l| !l.node).count();
        let c = &mut self.core;
        c.rx_ctl = raw[14 + 7 * f.via.len()];
        c.rx = f;
        c.rx_len = len;
        c.rx_number = number;
        c.free_number = free;
        c.in_rx = true;
        c.active_links = active;
        let (dest, src) = (c.rx.dest, c.rx.src);
        if let Some(i) = link {
            let l = &mut self.links[i];
            if !l.incoming() {
                c.receive(l);
            } else if c.rx.kind() == FrameKind::DISC {
                // the other station gives up before the host has answered the connect: it gets
                // the DM (no UA has gone out), the host the end of the link
                l.phase = Phase::Host;
                c.send_reply_u(Some(l), Unnumbered::Dm);
                c.event_reason(l, Reason::Normal);
            } else {
                c.receive_waiting(l);
            }
            // anything else for a pending link waits for accept or refuse
        } else if through.is_some() || c.is_for_host(&dest) || c.is_own(&dest) {
            // a free link block
            let mut t = Link::new(dest, src, reverse_path(&c.rx.via));
            t.node = through.is_some() || c.is_for_host(&dest);
            c.init_link(&mut t);
            c.receive(&mut t);
            // an incoming connect waits for the host; an answer held while the port is held
            // waits without the link
            if t.incoming() {
                self.links.push(t);
            } else if let Some(f) = t.pending_ctl.take() {
                c.held.push(Held::Own(f, None));
            }
        } else if self.links.iter().any(|l| !l.node && l.my == dest) && c.rx.pf && c.rx.cmd {
            c.send_reply_u(None, Unnumbered::Dm);
            if c.rx.kind() == FrameKind::SABM {
                c.connect_request();
            }
        }
        c.in_rx = false;
        let ends = matches!(c.rx.kind(), FrameKind::UA | FrameKind::DM);
        let last = c.rx.pf && !c.rx.cmd || ends;
        if c.master.is_some()
            && let Some(l) = link.and_then(|i| self.links.get_mut(i))
        {
            c.more_to_come(l);
        }
        self.purge();
        of.map(|handle| (handle, last))
    }

    /// The device holds frames handed over until the channel is free (true), or they are on
    /// the air (false). Meanwhile T1 and the round trip measurement rest, for at most 20 s in
    /// one go. Only for a device that knows; a KISS TNC does not tell.
    pub fn set_waiting(&mut self, on: bool) {
        let c = &mut self.core;
        if c.waiting != on {
            c.waiting = on;
            c.waited = 0;
        }
    }

    /// Whether the device tells when frames have gone out ([`Engine::frames_out`]) from now on.
    /// It has none at this moment.
    pub fn set_tells_out(&mut self, on: bool) {
        self.core.gone = on.then_some(self.core.sent - self.core.outbox.len() as u64);
    }

    /// The device tells of its frames, and has some that have not gone out.
    pub fn holds_frames(&self) -> bool {
        self.core.holds_frames()
    }

    /// A place in the row of frames sent: that of the last one handed over so far. With
    /// [`Engine::is_out`] it tells when that has gone out.
    pub fn mark(&self) -> Mark {
        let c = &self.core;
        Mark { frame: c.sent + c.held.len() as u64, at: c.on_air_until }
    }

    /// Whether the frames up to the mark have gone out: as the device tells, else as far as can
    /// be reckoned from their length ([`Engine::set_waiting`] is the caller's to look at).
    pub fn is_out(&self, mark: Mark) -> bool {
        let c = &self.core;
        match c.gone {
            Some(gone) => gone >= mark.frame,
            None => c.sent - c.outbox.len() as u64 >= mark.frame && c.now >= mark.at,
        }
    }

    /// Ms until the frames up to the mark can have gone out, as reckoned.
    pub fn until_out(&self, mark: Mark) -> u32 {
        u32::try_from(mark.at.saturating_sub(self.core.now)).unwrap_or(u32::MAX)
    }

    /// `n` more of the frames taken from the outbox have gone out (or will never do), in their
    /// order. T1 and the round trip measurement of a link start with its last one.
    pub fn frames_out(&mut self, n: usize) {
        let c = &mut self.core;
        let Some(before) = c.gone else { return };
        let gone = (before + n as u64).min(c.sent);
        c.gone = Some(gone);
        if !c.waiting {
            c.waited = 0;
        }
        if gone == c.sent {
            c.on_air_until = c.on_air_until.min(c.now);
            c.on_air_low = c.on_air_low.min(c.now);
        }
        let now_out = |frame: u64| before < frame && frame <= gone;
        for l in &mut self.links {
            if l.t1.is_running() && now_out(l.t1_frame) {
                l.t1 = Timer::ms(l.it1);
            }
            if l.rtt != 0 && !l.flags.dirty && now_out(l.rtt_frame) {
                (l.rtt, l.rtt_skip) = (1, 0);
            }
        }
    }

    /// Lets `elapsed` ms pass (at most one hour at a time): runs the timers T1, T2, T3 and the
    /// round trip measurement.
    pub fn advance(&mut self, elapsed: u32) {
        let dt = elapsed.min(3_600_000);
        if dt == 0 {
            return;
        }
        let c = &mut self.core;
        // the part of dt for which T1 rests
        let idle = match () {
            () if c.waiting => dt,
            // (of a link without a master each T1 rests by itself, below)
            () if c.master.is_some() && c.holds_frames() => dt.saturating_sub(c.send_left()),
            () => 0,
        };
        let rest = idle.min(WAIT_MAX - c.waited);
        if rest > 0 {
            c.waited += rest;
            c.on_air_until = c.on_air_until.max(c.now) + rest as u64;
            c.on_air_low = c.on_air_low.max(c.now) + rest as u64;
            if let Some(m) = &mut c.master {
                m.rest(rest as u64);
            }
        }
        let run = dt - rest;
        c.now += dt as u64;
        // the port stays held as long as there is a slave link, before the timers of the
        // other links run: they must not send meanwhile
        let live = |l: &Link| !l.incoming() && l.state != State::Disconnected;
        if self
            .links
            .iter()
            .any(|l| live(l) && l.slave() && l.dama_t.left().is_some_and(|t| t > dt))
        {
            c.dama_until = c.now + DAMA_HOLD;
        }
        for l in self.links.iter_mut() {
            if !live(l) {
                continue;
            }

            if c.master.is_some() {
                // the timers rest; `master_turn` counts the polls without an answer
                if l.tries > 0 {
                    l.outage = l.outage.saturating_add(run);
                }
                continue;
            }

            if l.slave() {
                // T1, T2 and T3 rest while the master polls
                if !l.dama_t.run(dt) {
                    continue;
                }
                l.dama = false;
                l.t1 = Timer::ms(dt);
                l.rs_type = None;
            }

            let mut run = run;
            if c.unsent(l)
                && let Some(left) = l.t1.left()
            {
                // the estimate runs out, then T1 rests until the device tells that its frame
                // has gone out
                let rest = run.saturating_sub(left.saturating_sub(l.it1));
                let rest = rest.min(WAIT_MAX - l.rested);
                l.rested += rest;
                run -= rest;
                if l.rested == WAIT_MAX {
                    // the device has not told: it does not hold up the frames after this one too
                    c.gone = c.gone.max(Some(l.t1_frame));
                }
            }

            if l.tries > 0 {
                l.outage = l.outage.saturating_add(run);
            }

            if run > 0 && l.t1.is_running() && l.t1.run(run) {
                l.flags.dirty = true;
                c.set_t3(l);
                if !c.unanswered(l) {
                    continue;
                }
                if l.n2 != 0 && l.tries >= l.n2 {
                    // past N2: poll less often, as FlexNet does
                    l.it1 = (l.it1 + l.it1 / 8 + 100).min(T1_HOLD_MAX.max(l.it1));
                }
                c.short_unanswered(l);
                c.stma(l, &STBL23A, &STBL23S);
            }

            if l.rtt != 0 {
                // with N2 = 0 a silent station keeps the measurement running without end
                l.rtt = l.rtt.saturating_add(run);
            }

            if l.rs_type.is_some() && l.t2.run(dt) {
                l.polls = l.polls.saturating_sub(1);
                c.flush_t2(l);
            }

            let busy = l.busy_poll.is_running() && run > 0 && l.busy_poll.run(run);
            let asks = busy && l.is_peer_busy() && !l.t1.is_running();
            if l.t3.is_running() && l.t3.run(dt) || asks {
                c.stma(l, &STBL24A, &STBL23S);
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
    /// after the data. A DAMA master goes on to the next user when it is time.
    pub fn process(&mut self) {
        let c = &mut self.core;
        if !c.gated() {
            for l in self.links.iter_mut() {
                if let Some(f) = l.pending_ctl.take() {
                    let f = up_to_date(l, f);
                    // a poll, SABM, DISC or FRMR held: T1 starts now that it goes out
                    let timed = f.cmd
                        && (f.pf
                            || matches!(
                                f.kind(),
                                FrameKind::SABM | FrameKind::SABME | FrameKind::DISC
                            ))
                        || f.kind() == FrameKind::FRMR;
                    c.put_link(l, f);
                    if timed {
                        c.set_t1(l);
                    }
                }
                // an answer has taken the place of a poll held: T1 polls again
                let asks = l.is_wait_ack() && c.master.is_none() && !l.slave();
                if asks && !l.t1.is_running() {
                    c.set_t1(l);
                }
            }
            c.send_held();
        }
        for l in self.links.iter_mut() {
            if l.incoming() {
                continue;
            }
            let sending = matches!(
                l.state,
                State::InfoTransfer | State::RejSent | State::DeviceBusy | State::RejSentDeviceBusy
            );
            // (a DAMA master sends them in the turn of the link; those of a held port wait until
            // it is released)
            if sending && l.vs == l.va && c.master.is_none() && !c.gated() {
                if !l.flags.one_by_one {
                    let k = l.k as usize;
                    c.sdi(l, k, false);
                } else {
                    c.sdi(l, 1, false);
                    l.vs = l.old_vs;
                }
            }
        }
        let master = c.master.is_some();
        for l in self.links.iter_mut() {
            if l.incoming() || l.state == State::Disconnected {
                continue;
            }
            l.time_busy_poll(!master && !l.slave());
            if l.flags.disc_after_data && l.send_list.is_empty() {
                c.disc(l);
            } else {
                c.deliver(l, false);
                if !l.flags.busy {
                    if !l.rcvd_list.is_empty() {
                        l.flags.busy = true;
                        // RNR at the next opportunity (AX.25 2.2, 6.4.10); a response waiting
                        // for T2 becomes the RNR
                        if l.state >= State::InfoTransfer && l.rs_type.is_none() {
                            c.set_t2(l, Supervisory::Rnr);
                        }
                        c.stma(l, &NO_ACTS, &STBL21S);
                    }
                } else if l.rcvd_list.is_empty() {
                    l.flags.busy = false;
                    if c.master.is_some() {
                        c.stma(l, &NO_ACTS, &MASTER22S);
                        // it could not send
                        l.poll.data();
                    } else {
                        c.stma(l, &STBL22A, &STBL22S);
                    }
                }
            }
        }
        self.purge();
        self.master_turn();
    }

    /// Ms until the next timer expires; None if none runs.
    pub fn next_timeout(&self) -> Option<u32> {
        if self.is_dama_master() {
            return self.master_timeout();
        }
        let c = &self.core;
        // the end of the hold after the last slave link (while there is one, its own timer)
        let slave = self.links.iter().any(|l| l.slave());
        // T1 rests as long as the device waits for the channel
        let rest = if c.waiting { WAIT_MAX - c.waited } else { 0 };
        let gate = if !slave && c.dama_until > c.now { (c.dama_until - c.now) as u32 } else { 0 };
        self.links
            .iter()
            .filter(|l| !l.incoming() && l.state != State::Disconnected)
            .flat_map(|l| {
                if l.slave() {
                    [l.dama_t.left(), None, None, None]
                } else {
                    let rest = if c.unsent(l) { WAIT_MAX - l.rested } else { rest };
                    let t2 = l.rs_type.and(l.t2.left());
                    [l.t1.left().map(|t| t + rest), t2, l.t3.left(), l.busy_poll.left()]
                }
            })
            .chain([(gate > 0).then_some(gate)])
            .flatten()
            .min()
    }

    /// Another station controls the port as DAMA master: we send only when polled. The device
    /// should then send as soon as the channel is free, the master expects the answer at once.
    /// Not while we are the master ([`Engine::is_dama_master`]), who waits for the channel.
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
        if !out.is_empty() || !self.links.iter().any(|l| l.incoming()) {
            self.core.released = false;
        }
        out
    }

    /// The events for the host, oldest first.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.core.events)
    }

    /// Frames wait for [`Self::take_outbox`].
    pub fn has_frames(&self) -> bool {
        !self.core.outbox.is_empty()
    }

    pub fn has_output(&self) -> bool {
        !self.core.outbox.is_empty() || !self.core.events.is_empty() || self.master_due()
    }
}
