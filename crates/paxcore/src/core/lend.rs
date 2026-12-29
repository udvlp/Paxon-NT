//! Ports lent to another Paxon ([`config::Device::lent`]).
//!
//! A lent port stays a port of this core: its device runs, the monitor and the list of the
//! stations heard go on, its frames take their turn on a shared transmitter. But nothing of
//! this core uses it: no connection, no beacon, no program, not PaxNet. Layer 2 runs at the
//! borrower ([`Command::BorrowPort`]), one at a time, which gets the frames received and has
//! its own sent ([`Command::Loan`]).
//!
//! While nobody has borrowed it, connects are turned down (DM) to the calls of this core and to
//! those the last borrower has sent under. For the first minute the port is silent instead:
//! over a short break of the network, or a restart, the links of the borrower go on.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ax25::Frame;

use super::{Core, Layer, PortEntry};
use crate::api::{
    Command, Event, LentPort, LoanCommand, LoanEnd, LoanEvent, LoanRefusal, RawFrame, RequestId,
};
use crate::ids::PortId;
use crate::link::own_calls;
use crate::port::{DeviceStatus, PortInfo};
use crate::say::Say;

/// How long a lent port nobody has borrowed is silent before it turns connects down.
const SILENT: Duration = Duration::from_secs(60);
/// The calls of a borrower that are remembered.
const MAX_CALLS: usize = 64;

/// The ports lent and who has borrowed them.
#[derive(Default)]
pub(super) struct Lending {
    lent: BTreeMap<PortId, Lent>,
    loans: Vec<Loan>,
    /// The number of the last loan.
    last: u32,
}

struct Lent {
    /// Since when nobody has borrowed it.
    alone: Instant,
    /// The calls its borrower has sent under.
    calls: Vec<String>,
}

struct Loan {
    id: u32,
    port: PortId,
    /// The name of the borrower's key.
    by: String,
    /// The borrower has been told that the device waits for the channel.
    waits: bool,
}

impl Lending {
    pub(super) fn has(&self, no: PortId) -> bool {
        self.lent.contains_key(&no)
    }

    fn borrowed(&self, no: PortId) -> bool {
        self.loans.iter().any(|l| l.port == no)
    }

    /// When the next port that nobody has borrowed begins to turn connects down.
    pub(super) fn timer(&self, now: Instant) -> Option<Instant> {
        let alone = self.lent.iter().filter(|(no, _)| !self.borrowed(**no));
        alone.map(|(_, l)| l.alone + SILENT).filter(|t| *t > now).min()
    }
}

impl Core {
    pub(super) fn is_lent(&self, no: PortId) -> bool {
        self.lending.has(no)
    }

    /// These ports are lent, and no others.
    pub(super) fn set_lent(&mut self, ports: &[PortId]) {
        let back: Vec<PortId> =
            self.lending.lent.keys().copied().filter(|p| !ports.contains(p)).collect();
        let new: Vec<PortId> = ports.iter().copied().filter(|p| !self.is_lent(*p)).collect();
        if back.is_empty() && new.is_empty() {
            return;
        }
        for no in back {
            self.end_loan(no, LoanEnd::Returned);
            self.lending.lent.remove(&no);
            self.lend_layer(no, None);
        }
        for &no in &new {
            // what this core has there ends before the port is another's
            if let Some(i) = self.port_index(no).filter(|&i| self.ports[i].running)
                && matches!(self.ports[i].layer, Layer::Frame(_))
            {
                self.stop_port(i, true, None, false);
                self.ports[i].running = true;
            }
            self.drop_kept(no);
            self.lending.lent.insert(no, Lent { alone: self.now.at, calls: Vec::new() });
            self.lend_layer(no, Some(Vec::new()));
        }
        self.refresh_node();
        for no in new {
            self.lent_status(no);
        }
    }

    /// The layer 2 of port `no` learns that the port is lent, and whose connects it turns down;
    /// None: it is this core's again.
    fn lend_layer(&mut self, no: PortId, lent: Option<Vec<String>>) {
        let compression = match lent {
            Some(_) => None,
            None => self.node.as_ref().and_then(|h| h.node().compression(node::Port(no.0))),
        };
        let back = lent.is_none();
        let Core { ports, settings, .. } = self;
        let Some(p) = ports.iter_mut().find(|p| p.no == no) else { return };
        let running = p.running;
        let Some(f) = p.frame() else { return };
        f.lend(lent, settings);
        match compression {
            Some(calls) => f.engine.set_compression(&calls),
            None => f.engine.clear_compression(),
        }
        if back && running {
            let info = p.info.clone();
            let text = info.as_ref().map(|i| i.ready_text.clone()).unwrap_or_default();
            self.port_status(no, DeviceStatus::Ready, text, info);
        }
    }

    /// What a lent port shows beside its state while it works; None: it is not lent.
    pub(super) fn lent_text(&self, no: PortId) -> Option<String> {
        self.is_lent(no).then(|| {
            let by = self.lending.loans.iter().find(|l| l.port == no);
            self.ext.say(&Say::Lent(by.map(|l| l.by.clone()).unwrap_or_default()))
        })
    }

    fn lent_status(&mut self, no: PortId) {
        if let Some(p) = self.ports.iter().find(|p| p.no == no && p.running) {
            let info = p.info.clone();
            self.port_status(no, DeviceStatus::Ready, String::new(), info);
        }
    }

    /// The loan of port `no` ends, and its borrower is told.
    pub(super) fn end_loan(&mut self, no: PortId, why: LoanEnd) {
        let Some(i) = self.lending.loans.iter().position(|l| l.port == no) else { return };
        let loan = self.lending.loans.remove(i).id;
        self.events.push(Event::Loan { loan, what: LoanEvent::Ended { why } });
        self.loan_gone(no);
    }

    /// Nobody uses port `no` any more.
    fn loan_gone(&mut self, no: PortId) {
        if let Some(l) = self.lending.lent.get_mut(&no) {
            l.alone = self.now.at;
        }
        if let Some(f) = self.ports.iter_mut().find(|p| p.no == no).and_then(PortEntry::frame) {
            f.set_loan_dama(false);
        }
        self.lent_status(no);
    }

    /// What the port tells about itself, or will once it is open.
    pub(super) fn info_of(&self, p: &PortEntry) -> Option<PortInfo> {
        p.info.clone().or_else(|| self.devices.info(self.kinds.get(&p.no)?))
    }

    /// Command::LentPorts.
    pub(super) fn lent_ports(&mut self, request: RequestId) {
        let lent = self.ports.iter().filter(|p| self.is_lent(p.no));
        let ports = lent.filter(|p| matches!(p.layer, Layer::Frame(_))).filter_map(|p| {
            let info = self.info_of(p)?;
            let by = self.lending.loans.iter().find(|l| l.port == p.no);
            let by = by.map(|l| l.by.clone()).unwrap_or_default();
            Some(LentPort { id: info.node_id(), name: info.name, by })
        });
        let ports = ports.collect();
        self.events.push(Event::LentPorts { request, ports });
    }

    /// Command::BorrowPort.
    pub(super) fn borrow_port(&mut self, request: RequestId, port: &str, by: String) {
        let result = self.new_loan(port, by);
        let (loan, refused) = match &result {
            Ok((loan, _)) => (Some(*loan), None),
            Err(e) => (None, Some(e.clone())),
        };
        let kind = result.as_ref().ok().and_then(|(_, no)| self.kinds.get(no));
        let calibration = kind.map(|k| self.devices.calibration(k)).unwrap_or_default();
        self.events.push(Event::PortBorrowed { request, loan, refused, calibration });
        let Ok((loan, no)) = result else { return };
        let what = if self.ports.iter().any(|p| p.no == no && p.running) {
            LoanEvent::Ready
        } else {
            // (what its device has said last)
            self.feed();
            let text = self.state.ports.get(&no).map(|p| p.detail.clone()).unwrap_or_default();
            LoanEvent::Lost { text }
        };
        self.events.push(Event::Loan { loan, what });
        self.lent_status(no);
    }

    fn new_loan(&mut self, port: &str, by: String) -> Result<(u32, PortId), LoanRefusal> {
        let ports = self.ports.iter().filter(|p| matches!(p.layer, Layer::Frame(_)));
        let (ports, ids): (Vec<PortId>, Vec<String>) =
            ports.filter_map(|p| Some((p.no, self.info_of(p)?.node_id()))).unzip();
        let no = PortInfo::named(&ids, port).map(|i| ports[i]).ok_or(LoanRefusal::UnknownPort)?;
        if !self.is_lent(no) {
            return Err(LoanRefusal::NotLent);
        }
        if let Some(l) = self.lending.loans.iter().find(|l| l.port == no) {
            if l.by != by {
                return Err(LoanRefusal::InUse { by: l.by.clone() });
            }
            // it has come back before its old connection was found broken
            self.end_loan(no, LoanEnd::Replaced);
        }
        self.lending.last = self.lending.last.wrapping_add(1);
        let id = self.lending.last;
        self.lending.loans.push(Loan { id, port: no, by, waits: false });
        self.lend_calls(no, Vec::new());
        Ok((id, no))
    }

    /// Command::Loan.
    pub(super) fn loan_command(&mut self, loan: u32, what: LoanCommand) {
        let Some(l) = self.lending.loans.iter().position(|l| l.id == loan) else { return };
        let port = self.lending.loans[l].port;
        match what {
            LoanCommand::Frames { frames } => self.loan_frames(port, frames),
            LoanCommand::Dama { on } => {
                let p = self.ports.iter_mut().find(|p| p.no == port);
                if let Some(f) = p.and_then(PortEntry::frame) {
                    f.set_loan_dama(on);
                }
            }
            LoanCommand::Calibrate { minutes } => {
                self.command(Command::Calibrate { port, minutes });
            }
            LoanCommand::TestSignal { signal, seconds } => {
                self.command(Command::TestSignal { port, signal, seconds });
            }
            LoanCommand::End => {
                self.lending.loans.remove(l);
                self.loan_gone(port);
            }
        }
    }

    /// The frames of the borrower go out like those of this core.
    fn loan_frames(&mut self, port: PortId, frames: Vec<RawFrame>) {
        let Core { ports, lending, .. } = self;
        let p = ports.iter_mut().find(|p| p.no == port && p.running);
        let Some(f) = p.and_then(PortEntry::frame) else { return };
        for RawFrame { data } in frames {
            // (one it repeats is another station's)
            let own = Frame::decode(&data).filter(|f| f.src.is_valid());
            if let Some(f) = own.filter(|f| !f.via.iter().any(|d| d.repeated))
                && let Some(l) = lending.lent.get_mut(&port)
            {
                let call = f.src.to_string();
                if !l.calls.contains(&call) {
                    if l.calls.len() == MAX_CALLS {
                        l.calls.remove(0);
                    }
                    l.calls.push(call);
                }
            }
            f.engine.send_raw(data);
        }
    }

    /// Gives `what` of port `no` to its borrower.
    pub(super) fn tell_borrower(&mut self, no: PortId, what: impl FnOnce() -> LoanEvent) {
        if let Some(l) = self.lending.loans.iter().find(|l| l.port == no) {
            self.events.push(Event::Loan { loan: l.id, what: what() });
        }
    }

    /// The connects port `no` turns down are those to `calls`.
    fn lend_calls(&mut self, no: PortId, calls: Vec<String>) {
        let Core { ports, settings, .. } = self;
        if let Some(f) = ports.iter_mut().find(|p| p.no == no).and_then(PortEntry::frame) {
            f.lend(Some(calls), settings);
        }
    }

    /// Before the rounds: the ports nobody has borrowed for a while turn connects down.
    pub(super) fn run_lending(&mut self) {
        let alone = |(no, l): (&PortId, &Lent)| {
            let long = self.now.at.saturating_duration_since(l.alone) >= SILENT;
            (!self.lending.borrowed(*no) && long).then_some(*no)
        };
        let due: Vec<PortId> = self.lending.lent.iter().filter_map(alone).collect();
        if due.is_empty() {
            return;
        }
        let mut calls = own_calls(&self.settings.my_calls);
        let node = self.node.as_ref().map(|h| h.settings().calls()).unwrap_or_default();
        calls.extend(node.iter().map(ToString::to_string));
        for no in due {
            let of_borrower = self.lending.lent.get(&no).map(|l| l.calls.clone());
            let mut all = calls.clone();
            all.extend(of_borrower.unwrap_or_default().into_iter().filter(|c| !calls.contains(c)));
            self.lend_calls(no, all);
        }
    }

    /// After the rounds: the borrowers learn whether their frames wait for the channel or the
    /// transmitter.
    pub(super) fn tell_borrowers(&mut self) {
        let Core { ports, lending, events, .. } = self;
        for l in &mut lending.loans {
            let f = ports.iter_mut().find(|p| p.no == l.port).and_then(PortEntry::frame);
            let waits = f.is_some_and(|f| f.waits() || f.holds());
            if std::mem::replace(&mut l.waits, waits) != waits {
                events.push(Event::Loan { loan: l.id, what: LoanEvent::Waiting { on: waits } });
            }
        }
    }
}
