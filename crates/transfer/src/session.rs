//! The frame every transfer runs in: a [`Session`] holds what all protocols share (the
//! connection, the limits, progress, the effective baud rate, the end) and a [`Machine`], the
//! protocol. The session makes a [`Transfer`] of it: it reports the baud rate, ends the
//! transfer exactly once, waits for a file being stored and hands on what arrives meanwhile.

use portable::time::Instant;

use crate::common::*;
use crate::drain::{Drain, Drained};

/// What a session keeps for its machine.
#[derive(Debug)]
pub struct Core {
    pub(crate) ctx: Context,
    pub(crate) limits: Limits,
    pub(crate) progress: Progress,
    pub(crate) rate: RateMeter,
    pub(crate) fin: Finishing,
}

impl Core {
    pub(crate) fn new(ctx: Context) -> Core {
        Core {
            ctx,
            limits: Limits::default(),
            progress: Progress::default(),
            rate: RateMeter::default(),
            fin: Finishing::default(),
        }
    }

    /// The transfer ends for `why` (the first reason counts) once the step is through.
    pub(crate) fn end(&mut self, why: EndReason) {
        self.fin.set(why);
    }

    /// The end is decided (and is being carried out or is over).
    pub(crate) fn ending(&self) -> bool {
        self.fin.is_set()
    }
}

/// How the end of a machine goes on.
pub enum Finish {
    /// Over; the received bytes after it belong to the text stream.
    Ended(Vec<u8>),
    /// Over, but the sender may go on: the rest of the file goes to the [`Drain`].
    Draining(Drain),
    /// The file is stored by the caller first ([`Work::Combine`]); the end comes with the
    /// result, the leftover with what arrives meanwhile (of which the [`Drain`] takes what is
    /// left of another file).
    Storing(Work, Vec<u8>, Option<Drain>),
}

/// A protocol in a [`Session`]. Each step writes its actions into `out`; a step that decides
/// the end calls `Core::end`, and the session then calls [`Machine::finish`], once.
pub trait Machine: Send + 'static {
    fn receive(&mut self, core: &mut Core, packet: &[u8], now: Instant, out: &mut Output);
    fn send_ready(&mut self, _core: &mut Core, _now: Instant, _out: &mut Output) {}
    fn wants_send_ready(&self) -> bool {
        false
    }
    /// As [`Transfer::waits_for_link`](crate::Transfer::waits_for_link).
    fn waits_for_link(&self) -> bool {
        false
    }
    /// One entry of the user's send queue; `None`: not now.
    fn user_text(&mut self, _core: &mut Core, _text: &[u8]) -> Option<Output> {
        None
    }
    /// The timer, after the baud rate: the timeouts of the protocol.
    fn poll(&mut self, _core: &mut Core, _now: Instant, _out: &mut Output) {}
    /// The result of an MD5 check the machine asked for.
    fn checked(&mut self, _core: &mut Core, _ok: bool, _out: &mut Output) {}
    /// The user cancels or the connection is gone; the end follows.
    fn stop(&mut self) {}
    /// The end for `why`: everything to do and tell, the sound included.
    fn finish(&mut self, core: &mut Core, why: EndReason, out: &mut Output) -> Finish;
    /// The file is stored: the rest of the end, after what storing it has to tell.
    fn stored(&mut self, _core: &mut Core, _why: EndReason, out: &mut Output) {
        out.push(Action::Baudrate(0));
    }
    fn file_name(&self) -> Vec<u8> {
        Vec::new()
    }
    fn shows_progress(&self) -> bool {
        true
    }
}

/// A running transfer: a [`Machine`] in its frame.
pub struct Session<M> {
    core: Core,
    m: M,
    /// The file is being stored: the end, with what arrives meanwhile.
    storing: Option<End>,
}

impl<M: Machine> Session<M> {
    pub(crate) fn new(ctx: Context, m: M) -> Self {
        Session { core: Core::new(ctx), m, storing: None }
    }

    /// The protocol.
    pub fn machine(&self) -> &M {
        &self.m
    }

    pub fn machine_mut(&mut self) -> &mut M {
        &mut self.m
    }

    /// A step of the machine; the end if it decided one.
    pub(crate) fn step(
        &mut self,
        out: &mut Output,
        f: impl FnOnce(&mut M, &mut Core, &mut Output),
    ) {
        f(&mut self.m, &mut self.core, out);
        self.terminate(out);
    }

    /// Carries out the end once it is decided, once.
    fn terminate(&mut self, out: &mut Output) {
        let Some(why) = self.core.fin.take() else { return };
        match self.m.finish(&mut self.core, why, out) {
            Finish::Ended(leftover) => out.end = Some(End::new(why, leftover)),
            Finish::Draining(drain) => {
                out.end = Some(End { drain: Some(drain), ..End::new(why, Vec::new()) })
            }
            Finish::Storing(work, leftover, drain) => {
                out.work = Some(work);
                self.storing = Some(End { drain, ..End::new(why, leftover) });
            }
        }
    }

    fn stop(&mut self, why: EndReason) -> Output {
        let mut out = Output::default();
        self.core.end(why);
        self.m.stop();
        self.terminate(&mut out);
        out
    }
}

impl<M: Machine> Transfer for Session<M> {
    fn receive(&mut self, packet: &[u8], now: Instant) -> Output {
        let mut out = Output::default();
        if self.core.fin.done() {
            // what comes while the file is stored is text again, after the end
            if let Some(end) = self.storing.as_mut() {
                end.leftover.extend_from_slice(packet);
            }
            return out;
        }
        self.step(&mut out, |m, c, o| m.receive(c, packet, now, o));
        out
    }

    fn send_ready(&mut self, now: Instant) -> Output {
        let mut out = Output::default();
        if !self.core.fin.done() {
            self.step(&mut out, |m, c, o| m.send_ready(c, now, o));
        }
        out
    }

    fn wants_send_ready(&self) -> bool {
        !self.core.fin.done() && self.m.wants_send_ready()
    }

    fn waits_for_link(&self) -> bool {
        self.m.waits_for_link()
    }

    fn user_text(&mut self, text: &[u8]) -> Option<Output> {
        if self.core.fin.done() {
            return None;
        }
        self.m.user_text(&mut self.core, text)
    }

    fn poll(&mut self, now: Instant) -> Output {
        let mut out = Output::default();
        let frack = self.core.ctx.frack;
        self.core.rate.poll(now, frack, &mut out);
        if !self.core.fin.done() {
            self.step(&mut out, |m, c, o| m.poll(c, now, o));
        }
        out
    }

    fn work_done(&mut self, done: WorkDone, _now: Instant) -> Output {
        let mut out = Output::default();
        match done {
            WorkDone::Md5(ok) => {
                if !self.core.fin.done() {
                    self.step(&mut out, |m, c, o| m.checked(c, ok, o));
                }
            }
            WorkDone::Combined(actions) => {
                if let Some(mut end) = self.storing.take() {
                    if let Some(d) = &mut end.drain {
                        let rest = std::mem::take(&mut end.leftover);
                        if let Drained::Over(text) = d.take(&rest) {
                            end = End::new(end.reason, text);
                        }
                    }
                    out.actions.extend(actions);
                    self.m.stored(&mut self.core, end.reason, &mut out);
                    out.end = Some(end);
                }
            }
        }
        out
    }

    fn set_frack(&mut self, frack: u32) {
        self.core.ctx.frack = frack;
    }

    fn set_limits(&mut self, limits: Limits) {
        self.core.limits = limits;
    }

    fn shows_progress(&self) -> bool {
        self.m.shows_progress()
    }

    fn cancel(&mut self) -> Output {
        self.stop(EndReason::Cancelled)
    }

    fn disconnected(&mut self) -> Output {
        // While the file is stored: it is stored all the same, the end is now. Without a
        // connection there is no text stream; what came meanwhile is only shown.
        if let Some(end) = self.storing.take() {
            let mut out = Output::default();
            if !end.leftover.is_empty() {
                out.push(Action::ShowReceived(end.leftover));
            }
            out.push(Action::Baudrate(0));
            out.end = Some(End::new(end.reason, Vec::new()));
            return out;
        }
        self.stop(EndReason::Disconnected)
    }

    fn is_done(&self) -> bool {
        self.core.fin.done() && self.storing.is_none()
    }

    fn progress(&self) -> (u64, u64) {
        (self.core.progress.done, self.core.progress.total)
    }

    fn file_name(&self) -> Vec<u8> {
        self.m.file_name()
    }
}
