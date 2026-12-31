//! An extension as an example: a modem with links of its own, as simple as can be. It sends one
//! frame at a time with the signal of the soundmodem (1200 baud AFSK or 9600 baud FSK) and waits for its
//! acknowledgement. Its description is `plain_modem.toml` beside it.
//!
//! The tests of `devices::addon` run links between two of them.

use std::collections::VecDeque;
use std::io;
use std::time::Duration;

use paxon_addon::message::{End, Ending, Frame, FrameKind};
use paxon_addon::runtime::{Core, Hello};
use paxon_addon::{FromAddon, SAMPLE_RATE, ToAddon, Unit};
use soundmodem::{Demodulator, Mode, Modulator};

const CALL: u8 = b'C';
const TAKEN: u8 = b'T';
const DATA: u8 = b'D';
const HAVE: u8 = b'H';
const BYE: u8 = b'B';
const TO_ALL: u8 = b'U';

/// Bytes of a frame, and those of a callsign in it.
const FRAME: usize = 128;
const CALLSIGN: usize = 9;
/// A frame without an answer is sent again after so many samples, and so often.
const PATIENCE: usize = 2 * SAMPLE_RATE as usize;
const TRIES: u32 = 5;
/// The transmitter gets this long before and after a frame.
const LEAD: Duration = Duration::from_millis(250);
const TAIL: Duration = Duration::from_millis(20);

/// `kind`, a number, both callsigns and the content.
struct Packet {
    kind: u8,
    number: u8,
    from: String,
    to: String,
    content: Vec<u8>,
}

impl Packet {
    fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![self.kind, self.number];
        for call in [&self.from, &self.to] {
            bytes.extend(format!("{call:CALLSIGN$}").bytes().take(CALLSIGN));
        }
        bytes.extend(&self.content);
        bytes
    }

    fn read(bytes: &[u8]) -> Option<Packet> {
        let (head, content) = bytes.split_at_checked(2 + 2 * CALLSIGN)?;
        let call = |b: &[u8]| String::from_utf8_lossy(b).trim_end().to_string();
        Some(Packet {
            kind: head[0],
            number: head[1],
            from: call(&head[2..2 + CALLSIGN]),
            to: call(&head[2 + CALLSIGN..]),
            content: content.to_vec(),
        })
    }
}

struct Link {
    handle: u16,
    my_call: String,
    other: String,
    up: bool,
    /// It ends once everything is sent; nothing more is told of a link not taken.
    ending: bool,
    told: bool,
    queue: VecDeque<u8>,
    /// The frame on its way, how often it has been sent and the samples since then.
    pending: Option<Packet>,
    tries: u32,
    waited: usize,
    /// The number of the next frame, and of the last one received.
    number: u8,
    had: u8,
    /// What the core was told last ([`FromAddon::Link`]).
    state: Option<FromAddon>,
}

struct Modem {
    core: Core,
    modulator: Modulator,
    demodulator: Demodulator,
    calls: Vec<String>,
    link: Option<Link>,
    next: u16,
    /// Packets that need no answer.
    out: VecDeque<Packet>,
    sending: bool,
    others: bool,
    open: bool,
    channel: Option<(bool, bool)>,
    finishing: bool,
}

impl Modem {
    fn tell(&mut self, message: FromAddon) -> io::Result<()> {
        self.core.tell(message)
    }

    fn packet(link: &Link, kind: u8, number: u8, content: Vec<u8>) -> Packet {
        Packet { kind, number, from: link.my_call.clone(), to: link.other.clone(), content }
    }

    fn show(&mut self, p: &Packet, sent: bool) -> io::Result<()> {
        let kind = match p.kind {
            CALL => FrameKind::Sabm,
            TAKEN => FrameKind::Ua,
            DATA => FrameKind::I,
            BYE => FrameKind::Disc,
            TO_ALL => FrameKind::Ui,
            _ => return Ok(()),
        };
        let (source, target, text) = (p.from.clone(), p.to.clone(), p.content.clone());
        let frame = Frame { source, target, kind, sent, text, ..Frame::default() };
        self.tell(FromAddon::Monitor { frame })
    }

    fn over(&mut self, why: End) -> io::Result<()> {
        match self.link.take() {
            Some(Link { handle, told: true, .. }) => {
                self.tell(FromAddon::Disconnected { handle, why })
            }
            _ => Ok(()),
        }
    }

    fn new_link(&mut self, my_call: String, other: String) -> &mut Link {
        self.next += 1;
        self.link.insert(Link {
            handle: self.next,
            my_call,
            other,
            up: false,
            ending: false,
            told: true,
            queue: VecDeque::new(),
            pending: None,
            tries: 0,
            waited: 0,
            number: 0,
            had: 0,
            state: None,
        })
    }

    fn command(&mut self, message: ToAddon) -> io::Result<()> {
        match message {
            ToAddon::Open => self.open = true,
            ToAddon::Closed => {
                (self.open, self.sending) = (false, false);
                self.out.clear();
                self.over(End::Failure)?;
            }
            ToAddon::Sent => self.sending = false,
            ToAddon::Others { hear, send } => self.others = hear || send,
            ToAddon::Connect { request, path, my_call } => {
                let busy = self.link.is_some();
                if busy || !self.open || path.contains(' ') {
                    return self.tell(FromAddon::ConnectResult { request, handle: None, busy });
                }
                let link = self.new_link(my_call, path);
                link.pending = Some(Modem::packet(link, CALL, 0, Vec::new()));
                let handle = Some(link.handle);
                self.tell(FromAddon::ConnectResult { request, handle, busy })?;
            }
            ToAddon::Refuse { handle, text } => {
                if let Some(l) = self.link.as_mut().filter(|l| l.handle == handle) {
                    l.queue.extend(text);
                    (l.ending, l.told) = (true, false);
                }
            }
            ToAddon::Disconnect { handle, how } => {
                let Some(l) = self.link.as_mut().filter(|l| l.handle == handle) else {
                    return Ok(());
                };
                l.ending = true;
                match how {
                    Ending::AfterData => {}
                    Ending::Now => l.queue.clear(),
                    Ending::Forget => self.over(End::Normal)?,
                }
            }
            ToAddon::Send { handle, data } => {
                if let Some(l) = self.link.as_mut().filter(|l| l.handle == handle) {
                    l.queue.extend(data);
                    // (the core wants to hear of it in any case)
                    l.state = None;
                }
            }
            ToAddon::SendUi { path, my_call, text } => {
                let to = path.split(' ').next().unwrap_or_default().to_string();
                let content = text.into_iter().take(FRAME).collect();
                self.out.push_back(Packet { kind: TO_ALL, number: 0, from: my_call, to, content });
            }
            ToAddon::Calls { calls } => self.calls = calls,
            ToAddon::Ping { request, .. } => {
                self.tell(FromAddon::Pinged { request, answered: None })?;
            }
            ToAddon::Finish => {
                self.finishing = true;
                if let Some(l) = &mut self.link {
                    l.ending = true;
                    l.queue.clear();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn hear(&mut self, samples: &[f32]) -> io::Result<()> {
        if !self.sending {
            let mut frames = Vec::new();
            self.demodulator.process(samples, |f| frames.push(f));
            for p in frames.iter().filter_map(|f| Packet::read(f)) {
                self.received(p)?;
            }
            if let Some(l) = &mut self.link {
                l.waited += samples.len();
            }
        }
        Ok(())
    }

    fn received(&mut self, p: Packet) -> io::Result<()> {
        self.show(&p, false)?;
        if p.kind == CALL && self.link.is_none() && self.calls.contains(&p.to) {
            let link = self.new_link(p.to.clone(), p.from.clone());
            link.up = true;
            let handle = link.handle;
            self.tell(FromAddon::Incoming { handle, path: p.from.clone(), my_call: p.to.clone() })?;
        }
        let Some(l) = self.link.as_mut().filter(|l| l.my_call == p.to && l.other == p.from) else {
            return Ok(());
        };
        let (handle, answers) =
            (l.handle, l.pending.as_ref().is_some_and(|q| q.number == p.number));
        match p.kind {
            CALL => self.out.push_back(Modem::packet(l, TAKEN, 0, Vec::new())),
            TAKEN if !l.up && answers => {
                (l.up, l.pending, l.tries) = (true, None, 0);
                self.tell(FromAddon::Connected { handle, path: p.from })?;
            }
            DATA | BYE => {
                let new = l.had != p.number;
                l.had = p.number;
                self.out.push_back(Modem::packet(l, HAVE, p.number, Vec::new()));
                if p.kind == BYE {
                    self.over(End::Normal)?;
                } else if new {
                    self.tell(FromAddon::Data { handle, data: p.content })?;
                }
            }
            HAVE if answers => {
                let last = l.pending.take().is_some_and(|q| q.kind == BYE);
                l.tries = 0;
                if last {
                    self.over(End::Normal)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Sends what is due once the channel is free.
    fn go_on(&mut self) -> io::Result<()> {
        let busy = self.demodulator.dcd();
        let channel = (busy, !busy && self.link.is_none() && self.out.is_empty());
        if self.channel.replace(channel) != Some(channel) {
            self.tell(FromAddon::Channel { busy: channel.0, free: channel.1 })?;
        }
        if self.finishing && self.link.is_none() && self.out.is_empty() && !self.sending {
            self.finishing = false;
            return self.tell(FromAddon::Finished);
        }
        if busy || self.others || self.sending || !self.open {
            return Ok(());
        }
        let packet = if let Some(p) = self.out.pop_front() {
            p
        } else {
            let Some(l) = &mut self.link else { return Ok(()) };
            if l.pending.is_none() && l.up {
                let content: Vec<u8> = l.queue.drain(..l.queue.len().min(FRAME)).collect();
                let kind = if content.is_empty() { BYE } else { DATA };
                if kind == DATA || l.ending {
                    l.number = l.number % 200 + 1;
                    l.pending = Some(Modem::packet(l, kind, l.number, content));
                }
            }
            let Some(p) = &l.pending else { return Ok(()) };
            if l.tries > 0 && l.waited < PATIENCE {
                return Ok(());
            }
            if l.tries == TRIES {
                return self.over(End::Failure);
            }
            (l.tries, l.waited) = (l.tries + 1, 0);
            Packet { content: p.content.clone(), ..Modem::packet(l, p.kind, p.number, Vec::new()) }
        };
        self.show(&packet, true)?;
        self.sending = true;
        let frames = [packet.to_bytes()];
        let samples = self.modulator.transmission(&frames, LEAD, TAIL);
        self.core.transmit(samples)
    }

    fn run(&mut self) -> io::Result<()> {
        while let Some(unit) = self.core.receive() {
            let answer = matches!(unit, Unit::Samples(_) | Unit::Message(ToAddon::Sent));
            match unit {
                Unit::Samples(block) => self.hear(&block)?,
                Unit::Message(m) => self.command(m)?,
            }
            self.go_on()?;
            if let Some(l) = self.link.as_mut().filter(|l| l.told) {
                let pending = l.pending.as_ref().map_or(0, |p| p.content.len());
                let waiting = (l.queue.len() + pending) as u32;
                let (handle, up, ending) = (l.handle, l.up, l.ending);
                let state = FromAddon::Link { handle, up, ending, waiting, wanted: 512 };
                if l.state.as_ref() != Some(&state) {
                    l.state = Some(state.clone());
                    self.tell(state)?;
                }
            }
            if answer {
                self.tell(FromAddon::Heard)?;
            }
        }
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let (mut core, hello): (Core, Hello) = Core::on_stdio()?;
    let mode = match hello.setting("speed") {
        "1200" => Mode::Afsk1200,
        "9600" => Mode::G3ruh9600,
        other => return core.refuse(&format!("no speed \"{other}\"")),
    };
    core.hello(&format!("{} baud", mode.baud()))?;
    eprintln!("a modem as simple as can be");
    let mut modem = Modem {
        core,
        modulator: Modulator::new(mode, SAMPLE_RATE),
        demodulator: Demodulator::new(mode, SAMPLE_RATE),
        calls: hello.calls,
        link: None,
        next: 0,
        out: VecDeque::new(),
        sending: false,
        others: false,
        open: false,
        channel: None,
        finishing: false,
    };
    modem.run()
}
